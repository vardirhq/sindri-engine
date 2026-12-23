//! A frame's draws share a render pass, and none of them sees what the one
//! before it left set: above all the part of the target it was cut to.

use glam::{Mat4, Vec3};
use sindri_gpu::{GpuContext, GpuRequestOptions};
use sindri_render::{
    ClearOperations, DepthTarget, ExtractedFrame, FrameCamera, FrameCommand, FramePass,
    FrameRenderers, FrameTarget, GlyphRenderer, OffscreenTarget, RenderLayer, RenderStage,
    ShapeRenderer, SpriteBatchRenderer, SpriteDepth, SpriteInstance, TextRenderer, Texture2D,
    TextureId, TextureRegistry, TexturedCubeRenderer, Viewport, encode_prepared_frame,
};

const SIZE: u32 = 64;

fn gpu() -> Option<GpuContext> {
    match pollster::block_on(GpuContext::request(
        &wgpu::Instance::default(),
        None,
        &GpuRequestOptions::default(),
    )) {
        Ok(gpu) => Some(gpu),
        Err(error) => {
            assert!(
                std::env::var_os("SINDRI_REQUIRE_GPU").is_none(),
                "required GPU unavailable: {error}"
            );
            None
        }
    }
}

/// A square `size` across, where the whole target is two, cut to `clip`.
fn square(
    texture: TextureId,
    stage: RenderStage,
    size: f32,
    color: [f32; 4],
    clip: Option<[u32; 4]>,
) -> FramePass {
    FramePass::new(
        stage,
        RenderLayer::WORLD,
        FrameCamera {
            view_projection: Mat4::IDENTITY,
            position: Vec3::ZERO,
        },
        FrameCommand::SpriteBatch {
            texture,
            normal_map: None,
            mask: None,
            shader: None,
            depth: SpriteDepth::Ignore,
            instances: vec![SpriteInstance::new(
                Mat4::from_scale(Vec3::new(size, size, 1.0)),
                color,
            )],
        },
    )
    .with_clip(clip)
}

#[test]
fn one_pass_holds_them_all_and_a_clip_ends_with_its_draw() {
    let Some(gpu) = gpu() else {
        return;
    };
    let (device, queue) = (&gpu.device, &gpu.queue);
    let format = OffscreenTarget::FORMAT;
    let target = OffscreenTarget::new(device, SIZE, SIZE).unwrap();
    let depth = DepthTarget::new(device, SIZE, SIZE);
    let mut textures = TextureRegistry::new(device, queue);
    let white =
        textures.insert(Texture2D::from_rgba8(device, queue, "white", 1, 1, &[255; 4]).unwrap());
    let mut sprites = SpriteBatchRenderer::new(device, format);

    let mut frame = ExtractedFrame::new(
        Viewport::new(SIZE, SIZE),
        ClearOperations {
            color: [0.0, 0.0, 0.0, 1.0],
            ..ClearOperations::default()
        },
    );
    let world = RenderStage::Transparent2d;
    for (stage, size, color, clip) in [
        (world, 2.0, [1.0, 0.0, 0.0, 1.0], Some([0, 0, 16, SIZE])),
        (world, 2.0, [0.0, 1.0, 0.0, 1.0], Some([48, 0, 16, SIZE])),
        (world, 0.5, [0.0, 0.0, 1.0, 1.0], None),
        (RenderStage::Overlay, 0.125, [1.0; 4], None),
    ] {
        frame.push(square(white, stage, size, color, clip));
    }
    let frame = frame.prepare().unwrap();

    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    encode_prepared_frame(
        FrameRenderers {
            cube: &mut TexturedCubeRenderer::new(device, format),
            sprites: &mut sprites,
            text: &mut TextRenderer::new(),
            glyphs: &mut GlyphRenderer::new(device, format),
            shapes: &mut ShapeRenderer::new(device, format),
            textures: &textures,
        },
        device,
        queue,
        &mut encoder,
        FrameTarget {
            color: target.view(),
            depth: &depth,
            overlay: None,
        },
        &frame,
    )
    .unwrap();
    let readback = target.copy_to_buffer(device, &mut encoder).unwrap();
    queue.submit([encoder.finish()]);
    let pixels = readback.read_rgba8(device).unwrap();
    let at = |x: u32, y: u32| {
        let index = ((y * SIZE + x) * 4) as usize;
        [pixels[index], pixels[index + 1], pixels[index + 2]]
    };

    assert_eq!(at(4, 32), [255, 0, 0], "cut to the left");
    assert_eq!(at(60, 32), [0, 255, 0], "cut to the right");
    assert_eq!(at(20, 32), [0; 3], "between them");
    assert_eq!(at(26, 26), [0, 0, 255], "not cut at all");
    assert_eq!(at(32, 32), [255; 3], "the interface on top");
    let drawn = sprites.draw_stats();
    assert_eq!((drawn.draw_calls, drawn.render_passes), (4, 1));
}
