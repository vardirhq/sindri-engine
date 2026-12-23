//! What makes a world look photographed rather than painted: surfaces that
//! reflect what is round them, light brighter than white, and closed corners.

use glam::{Mat4, Quat, Vec3};
use sindri_gpu::{GpuContext, GpuRequestOptions};
use sindri_render::{
    Bloom, BloomSettings, ClearOperations, DepthTarget, ExtractedFrame, FrameCamera, FrameCommand,
    FramePass, FrameRenderers, FrameTarget, GlyphRenderer, Lighting, MaterialFactors,
    OcclusionSettings, OffscreenTarget, PostProcessSettings, RenderLayer, RenderStage,
    RoomReflection, ShadowSettings, Shape, ShapeBlend, ShapeInstance, ShapeRenderer, Sky,
    SpriteBatchRenderer, SpriteDepth, SpriteInstance, Surroundings, TextAlign, TextInstance,
    TextRenderer, Texture2D, TextureId, TextureRegistry, TexturedCubeRenderer, ToneMapping,
    Viewport, WorldLighting, encode_lit_frame,
};

const SIZE: u32 = 128;

/// Pictures of the surroundings: white in front of the world, and one flat red.
struct Pictures {
    white: TextureId,
    red: TextureId,
    /// Blue above and black below.
    above: TextureId,
}

struct Studio {
    gpu: GpuContext,
    cube: TexturedCubeRenderer,
    sprites: SpriteBatchRenderer,
    shapes: ShapeRenderer,
    glyphs: GlyphRenderer,
    text: TextRenderer,
    textures: TextureRegistry,
    pictures: Pictures,
    bloom: Bloom,
    sun: f32,
    softness: f32,
}

/// One cube, or two, and what they are made of.
struct Shot {
    cubes: Vec<(Mat4, MaterialFactors)>,
    /// What else stands in the world, drawn after the cubes.
    others: Vec<FrameCommand>,
    surroundings: Surroundings,
    settings: PostProcessSettings,
}

impl Shot {
    fn of(cubes: Vec<(Mat4, MaterialFactors)>) -> Self {
        Self {
            cubes,
            others: Vec::new(),
            surroundings: Surroundings::default(),
            settings: PostProcessSettings {
                hdr: true,
                ..PostProcessSettings::default()
            },
        }
    }
}

impl Studio {
    fn new() -> Option<Self> {
        let gpu = match pollster::block_on(GpuContext::request(
            &wgpu::Instance::default(),
            None,
            &GpuRequestOptions::default(),
        )) {
            Ok(gpu) => gpu,
            Err(error) => {
                assert!(
                    std::env::var_os("SINDRI_REQUIRE_GPU").is_none(),
                    "required GPU unavailable: {error}"
                );
                return None;
            }
        };
        let mut textures = TextureRegistry::new(&gpu.device, &gpu.queue);
        let mut picture = |pixels: &[u8]| {
            let height = u32::try_from(pixels.len() / 4).unwrap();
            textures.insert(
                Texture2D::from_rgba8(&gpu.device, &gpu.queue, "picture", 1, height, pixels)
                    .unwrap(),
            )
        };
        let pictures = Pictures {
            white: picture(&[255; 4]),
            red: picture(&[255, 0, 0, 255]),
            above: picture(&[[0, 0, 255, 255].repeat(64), [0, 0, 0, 255].repeat(64)].concat()),
        };
        let format = OffscreenTarget::FORMAT;
        let mut bloom = Bloom::new(&gpu.device, format);
        bloom.resize(&gpu.device, SIZE, SIZE);
        let mut text = TextRenderer::new();
        text.bind_font(
            "inter",
            "Inter",
            include_bytes!("../../../editor/assets/Inter.ttf").to_vec(),
        );
        Some(Self {
            cube: TexturedCubeRenderer::new(&gpu.device, format),
            sprites: SpriteBatchRenderer::new(&gpu.device, format),
            shapes: ShapeRenderer::new(&gpu.device, format),
            glyphs: GlyphRenderer::new(&gpu.device, format),
            text,
            textures,
            pictures,
            bloom,
            sun: 0.0,
            softness: 0.0,
            gpu,
        })
    }

    /// Looks from +Z at the origin, with no lamp but the sun.
    fn take(&mut self, shot: &Shot) -> Vec<u8> {
        let eye = Vec3::new(0.0, 0.0, 4.0);
        let camera = FrameCamera {
            view_projection: glam::camera::rh::proj::directx::perspective(0.8, 1.0, 0.1, 50.0)
                * glam::camera::rh::view::look_at_mat4(eye, Vec3::ZERO, Vec3::Y),
            position: eye,
        };
        self.cube.set_lighting(WorldLighting {
            ambient_intensity: 0.0,
            directional_intensity: self.sun,
            directional_direction: [0.5, 0.0, -1.0],
            ..WorldLighting::default()
        });
        self.cube.set_shadows(
            &self.gpu.device,
            ShadowSettings {
                enabled: self.sun > 0.0,
                map_size: 256,
                distance: 8.0,
                softness: self.softness,
                ..ShadowSettings::default()
            },
        );
        let clear = ClearOperations {
            color: [0.0, 0.0, 0.0, 1.0],
            depth: 1.0,
        };
        let mut frame = ExtractedFrame::new(Viewport::new(SIZE, SIZE), clear);
        frame.set_surroundings(shot.surroundings.clone());
        for (model, material) in &shot.cubes {
            let mut pass = FramePass::new(
                RenderStage::Opaque3d,
                RenderLayer::WORLD,
                camera,
                FrameCommand::TexturedCube {
                    model: *model,
                    texture: self.pictures.white,
                },
            );
            pass.material = Some(*material);
            frame.push(pass);
        }
        for command in &shot.others {
            frame.push(FramePass::new(
                RenderStage::Transparent2d,
                RenderLayer::WORLD,
                camera,
                command.clone(),
            ));
        }
        let frame = frame.prepare().unwrap();
        let device = &self.gpu.device;
        let target = OffscreenTarget::new(device, SIZE, SIZE).unwrap();
        let depth = DepthTarget::new(device, SIZE, SIZE);
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        encode_lit_frame(
            FrameRenderers {
                cube: &mut self.cube,
                sprites: &mut self.sprites,
                shapes: &mut self.shapes,
                glyphs: &mut self.glyphs,
                text: &mut self.text,
                textures: &self.textures,
            },
            device,
            &self.gpu.queue,
            &mut encoder,
            FrameTarget {
                color: target.view(),
                depth: &depth,
                overlay: None,
            },
            &frame,
            Lighting {
                bloom: &mut self.bloom,
                settings: shot.settings,
            },
        )
        .unwrap();
        let readback = target.copy_to_buffer(device, &mut encoder).unwrap();
        self.gpu.queue.submit([encoder.finish()]);
        readback.read_rgba8(device).unwrap()
    }
}

fn pixel(image: &[u8], x: u32, y: u32) -> [u8; 3] {
    let at = ((y * SIZE + x) * 4) as usize;
    [image[at], image[at + 1], image[at + 2]]
}

fn middle(image: &[u8]) -> [u8; 3] {
    pixel(image, SIZE / 2, SIZE / 2)
}

fn metal(roughness: f32) -> MaterialFactors {
    MaterialFactors {
        metallic: 1.0,
        roughness,
        ..MaterialFactors::default()
    }
}

fn sky(texture: TextureId, intensity: f32, visible: bool) -> Sky {
    Sky {
        texture,
        intensity,
        turn: 0.0,
        visible,
    }
}

#[test]
fn metal_reflects_the_sky_and_a_room_takes_its_place() {
    let Some(mut studio) = Studio::new() else {
        return;
    };
    let mut shot = Shot::of(vec![(Mat4::IDENTITY, metal(0.2))]);
    assert_eq!(middle(&studio.take(&shot)), [0; 3], "nothing to reflect");

    shot.surroundings.sky = Some(sky(studio.pictures.white, 1.0, false));
    let image = studio.take(&shot);
    assert!(
        middle(&image).iter().all(|c| *c > 200),
        "{:?}",
        middle(&image)
    );
    assert_eq!(pixel(&image, 2, 2), [0; 3], "a hidden sky is not drawn");

    let mut room = RoomReflection {
        texture: studio.pictures.red,
        center: [0.0; 3],
        size: [3.0; 3],
        intensity: 1.0,
        fade: 0.1,
    };
    shot.surroundings.rooms = vec![room];
    let [r, g, b] = middle(&studio.take(&shot));
    assert!(r > 200 && g < 12 && b < 12, "in the room: {r} {g} {b}");
    room.center = [9.0, 0.0, 0.0];
    shot.surroundings.rooms = vec![room];
    assert!(
        middle(&studio.take(&shot)).iter().all(|c| *c > 200),
        "outside the room the sky is reflected"
    );
}

#[test]
fn a_matte_face_takes_its_light_from_the_side_it_faces() {
    let Some(mut studio) = Studio::new() else {
        return;
    };
    let matte = MaterialFactors {
        roughness: 1.0,
        ..MaterialFactors::default()
    };
    // Tipped towards the camera, so the top shows above the front.
    let tipped = Mat4::from_quat(Quat::from_rotation_x(0.7));
    let mut shot = Shot::of(vec![(tipped, matte)]);
    shot.surroundings.sky = Some(sky(studio.pictures.above, 1.0, true));
    let image = studio.take(&shot);
    let (top, front) = (pixel(&image, SIZE / 2, 45), pixel(&image, SIZE / 2, 90));
    assert!(top[2] > front[2] + 40, "top {top:?}, front {front:?}");
    assert!(pixel(&image, 2, 2)[2] > 250, "the sky shows above");
    assert_eq!(
        pixel(&image, 2, SIZE - 3),
        [0; 3],
        "and its dark half below"
    );
}

#[test]
fn light_brighter_than_white_is_kept_for_the_exposure() {
    let Some(mut studio) = Studio::new() else {
        return;
    };
    let lamp = MaterialFactors {
        base_color: [0.0, 0.0, 0.0, 1.0],
        emissive: [4.0; 3],
        ..MaterialFactors::default()
    };
    let mut shot = Shot::of(vec![(Mat4::IDENTITY, lamp)]);
    shot.settings.exposure = -2.0;
    let kept = middle(&studio.take(&shot))[0];
    shot.settings.hdr = false;
    let clipped = middle(&studio.take(&shot))[0];
    assert!(kept > 250, "four, two stops down, is white: {kept}");
    assert!(
        (120..150).contains(&clipped),
        "one, two stops down: {clipped}"
    );
}

/// Contrast about a half took a fixed amount off every channel, which cut dim
/// surfaces to black and left what survived in one primary.
#[test]
fn contrast_deepens_a_shadow_without_cutting_it() {
    let Some(mut studio) = Studio::new() else {
        return;
    };
    let dim = MaterialFactors {
        base_color: [0.0, 0.0, 0.0, 1.0],
        emissive: [0.02, 0.014, 0.008],
        ..MaterialFactors::default()
    };
    let mut shot = Shot::of(vec![(Mat4::IDENTITY, dim)]);
    let plain = middle(&studio.take(&shot));
    shot.settings.contrast = 1.2;
    let deeper = middle(&studio.take(&shot));
    for channel in 0..3 {
        assert!(
            deeper[channel] < plain[channel],
            "{deeper:?} from {plain:?}"
        );
        assert!(deeper[channel] > 8, "{deeper:?} from {plain:?}");
    }
}

#[test]
fn the_agx_curve_takes_a_bright_color_toward_white() {
    let Some(mut studio) = Studio::new() else {
        return;
    };
    let red = |light: f32| MaterialFactors {
        base_color: [0.0, 0.0, 0.0, 1.0],
        emissive: [light, light * 0.05, light * 0.05],
        ..MaterialFactors::default()
    };
    let mut through = |curve, light| {
        let mut shot = Shot::of(vec![(Mat4::IDENTITY, red(light))]);
        shot.settings.tone_mapping = curve;
        middle(&studio.take(&shot))
    };
    let [r, g, _] = through(ToneMapping::Agx, 0.2);
    assert!(r > g + 40, "an ordinary red is red: {r} {g}");
    let [r, g, _] = through(ToneMapping::Agx, 12.0);
    let [_, clipped, _] = through(ToneMapping::None, 2.0);
    assert!(
        r > 200 && g > clipped + 40,
        "a blinding one is pale: {r} {g}, not {clipped}"
    );
}

/// Every step of the glow shares a submission, so each needs its own settings:
/// sharing them, the blur ran in no direction and the glow never left its lamp.
#[test]
fn more_blur_passes_carry_a_glow_further() {
    let Some(mut studio) = Studio::new() else {
        return;
    };
    let lamp = MaterialFactors {
        emissive: [1.0; 3],
        ..MaterialFactors::default()
    };
    let small = Mat4::from_scale(Vec3::splat(0.4));
    let mut beside = |hdr, passes| {
        let mut shot = Shot::of(vec![(small, lamp)]);
        shot.settings.hdr = hdr;
        shot.settings.bloom = BloomSettings {
            enabled: true,
            threshold: 0.5,
            passes,
            intensity: 1.0,
            ..BloomSettings::default()
        };
        // The lamp reaches about 17 pixels either side of the middle.
        pixel(&studio.take(&shot), SIZE / 2 + 34, SIZE / 2)[0]
    };
    for hdr in [false, true] {
        let (near, far) = (beside(hdr, 1), beside(hdr, 3));
        assert!(far > near + 12, "hdr {hdr}: {near} then {far}");
    }
}

#[test]
fn a_closed_corner_is_darker_than_an_open_wall() {
    let Some(mut studio) = Studio::new() else {
        return;
    };
    let matte = MaterialFactors {
        roughness: 1.0,
        base_color: [0.5, 0.5, 0.5, 1.0],
        ..MaterialFactors::default()
    };
    // A box standing on a wall that faces the camera.
    let wall = Mat4::from_scale_rotation_translation(
        Vec3::new(4.0, 4.0, 0.2),
        Quat::IDENTITY,
        Vec3::new(0.0, 0.0, -0.5),
    );
    let post = Mat4::from_scale_rotation_translation(
        Vec3::new(0.6, 0.6, 0.4),
        Quat::IDENTITY,
        Vec3::new(0.0, 0.0, -0.2),
    );
    let mut shot = Shot::of(vec![(wall, matte), (post, matte)]);
    shot.surroundings.sky = Some(sky(studio.pictures.white, 1.0, false));
    let open = studio.take(&shot);
    shot.settings.occlusion = OcclusionSettings {
        enabled: true,
        radius: 0.4,
        strength: 1.0,
    };
    let closed = studio.take(&shot);
    // The post's side falls about 13 pixels from the middle.
    let beside = |image: &[u8]| i32::from(pixel(image, SIZE / 2 + 16, SIZE / 2)[0]);
    let away = |image: &[u8]| i32::from(pixel(image, SIZE - 12, SIZE / 2)[0]);
    assert!(
        beside(&closed) + 12 < beside(&open),
        "the corner: {} then {}",
        beside(&open),
        beside(&closed)
    );
    assert!(
        (away(&closed) - away(&open)).abs() <= 6,
        "the open wall: {} then {}",
        away(&open),
        away(&closed)
    );
}

#[test]
fn antialiasing_steps_between_an_edge_and_what_is_behind_it() {
    let Some(mut studio) = Studio::new() else {
        return;
    };
    let lamp = MaterialFactors {
        emissive: [1.0; 3],
        ..MaterialFactors::default()
    };
    let leaning = Mat4::from_quat(Quat::from_rotation_z(0.2));
    let mut shot = Shot::of(vec![(leaning, lamp)]);
    let between = |image: &[u8]| {
        image
            .chunks_exact(4)
            .filter(|p| (30..225).contains(&p[0]))
            .count()
    };
    let jagged = between(&studio.take(&shot));
    shot.settings.antialias = true;
    let smooth = between(&studio.take(&shot));
    assert!(jagged < 8, "every pixel is one or the other: {jagged}");
    assert!(smooth > 60, "the edge is stepped: {smooth}");
}

/// A square standing over a floor, both seen from above, in a slanting sun.
#[test]
fn a_soft_shadow_fades_out_across_its_edge() {
    let Some(mut studio) = Studio::new() else {
        return;
    };
    let matte = MaterialFactors {
        roughness: 1.0,
        ..MaterialFactors::default()
    };
    let floor = Mat4::from_scale_rotation_translation(
        Vec3::new(4.0, 4.0, 0.2),
        Quat::IDENTITY,
        Vec3::new(0.0, 0.0, -0.5),
    );
    let shade = Mat4::from_scale(Vec3::new(0.5, 0.5, 0.1));
    let shot = Shot::of(vec![(floor, matte), (shade, matte)]);
    studio.sun = 2.0;
    let mut steps = |softness| {
        studio.softness = softness;
        let image = studio.take(&shot);
        let row: Vec<u8> = (0..SIZE).map(|x| pixel(&image, x, SIZE / 2)[0]).collect();
        let (dark, light) = (row.iter().min().unwrap(), row.iter().max().unwrap());
        assert!(light - dark > 100, "there is a shadow: {dark} to {light}");
        row.iter()
            .filter(|value| **value > dark + 12 && **value + 12 < *light)
            .count()
    };
    let (crisp, soft) = (steps(0.0), steps(2.0));
    assert!(soft >= crisp + 3, "{crisp} then {soft} pixels of edge");
}

#[test]
fn a_wire_thinner_than_a_pixel_is_a_line_rather_than_dots() {
    let Some(mut studio) = Studio::new() else {
        return;
    };
    let lamp = MaterialFactors {
        emissive: [1.0; 3],
        ..MaterialFactors::default()
    };
    // About a third of a pixel wide, and leaning, so it crosses the columns.
    let wire = Mat4::from_quat(Quat::from_rotation_z(0.05))
        * Mat4::from_scale(Vec3::new(0.009, 2.0, 0.009));
    let mut shot = Shot::of(vec![(wire, lamp)]);
    let missing = |image: &[u8]| {
        (40..88)
            .filter(|y| (0..SIZE).all(|x| pixel(image, x, *y)[0] < 20))
            .count()
    };
    let dotted = missing(&studio.take(&shot));
    shot.settings.antialias = true;
    let whole = missing(&studio.take(&shot));
    assert!(dotted > 12, "one sample misses it: {dotted} rows");
    assert_eq!(whole, 0, "four samples catch it on every row");
}

#[test]
fn everything_a_world_holds_draws_into_a_smooth_one() {
    let Some(mut studio) = Studio::new() else {
        return;
    };
    let mut shot = Shot::of(Vec::new());
    let at = |x: f32, y: f32| {
        Mat4::from_scale_rotation_translation(
            Vec3::splat(0.6),
            Quat::IDENTITY,
            Vec3::new(x, y, 0.0),
        )
    };
    let sprites = |depth, x| FrameCommand::SpriteBatch {
        texture: studio.pictures.white,
        normal_map: None,
        mask: None,
        shader: None,
        depth,
        instances: vec![SpriteInstance::new(at(x, 0.8), [1.0; 4])],
    };
    shot.others = vec![
        sprites(SpriteDepth::Test, -0.8),
        sprites(SpriteDepth::Write, 0.8),
        FrameCommand::Shapes {
            blend: ShapeBlend::Over,
            instances: vec![ShapeInstance::filled(
                at(0.0, -0.8),
                Shape::Ellipse,
                [1.0; 4],
            )],
        },
        FrameCommand::Text {
            depth: SpriteDepth::Test,
            instances: vec![
                TextInstance::new(
                    "M",
                    "inter",
                    [0.0, 0.0],
                    0.8,
                    1.0,
                    [1.0; 4],
                    [TextAlign::Middle; 2],
                )
                .unwrap(),
            ],
        },
    ];
    // Smooth, then not, then smooth: a renderer must not keep the pipelines
    // of the target before.
    for antialias in [true, false, true] {
        shot.settings.antialias = antialias;
        let image = studio.take(&shot);
        let lit = |x: std::ops::Range<u32>, y: std::ops::Range<u32>| {
            x.flat_map(|x| y.clone().map(move |y| (x, y)))
                .any(|(x, y)| pixel(&image, x, y)[0] > 200)
        };
        assert!(lit(28..40, 28..40), "the sprite, antialias {antialias}");
        assert!(lit(88..100, 28..40), "the solid, antialias {antialias}");
        assert!(lit(60..68, 90..100), "the shape, antialias {antialias}");
        assert!(lit(54..80, 54..80), "the words, antialias {antialias}");
    }
}
