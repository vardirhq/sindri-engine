//! What an added sprite does to what is behind it: nothing is taken away.
//!
//! Both kinds go through one pipeline, told apart by a flag in the shader, so
//! the only honest check is the pixel each leaves over a known one.

use glam::Mat4;
use sindri_gpu::{GpuContext, GpuRequestOptions};
use sindri_render::{
    ClearOperations, DepthTarget, OffscreenTarget, SpriteBatchRenderer, SpriteDepth,
    SpriteInstance, Texture2D, TextureRegistry, encode_clear,
};

/// Set wherever a software adapter is installed on purpose, so a machine that
/// exists to run this cannot skip it.
const REQUIRE_GPU: &str = "SINDRI_REQUIRE_GPU";
const SIZE: u32 = 16;
/// Rounding through an sRGB target moves a byte or so.
const TOLERANCE: f32 = 3.0;

const BEHIND: [f32; 3] = [0.1, 0.4, 0.2];
const FRONT: [f32; 4] = [0.6, 0.2, 0.1, 0.5];

/// The middle pixel with `front` drawn over a covering sprite, in one batch.
fn over_what_is_behind(front: impl Fn(SpriteInstance) -> SpriteInstance) -> Option<[f32; 3]> {
    let instance = wgpu::Instance::default();
    let gpu = match pollster::block_on(GpuContext::request(
        &instance,
        None,
        &GpuRequestOptions::default(),
    )) {
        Ok(gpu) => gpu,
        Err(error) => {
            assert!(
                std::env::var_os(REQUIRE_GPU).is_none(),
                "{REQUIRE_GPU} is set but no adapter could be requested: {error}"
            );
            eprintln!("skipping: no GPU adapter ({error})");
            return None;
        }
    };
    let target = OffscreenTarget::new(&gpu.device, SIZE, SIZE).expect("a small target is valid");
    let depth = DepthTarget::new(&gpu.device, SIZE, SIZE);
    let mut textures = TextureRegistry::new(&gpu.device, &gpu.queue);
    let white = textures.insert(
        Texture2D::from_rgba8(&gpu.device, &gpu.queue, "white", 1, 1, &[255; 4])
            .expect("one texel is valid"),
    );
    let mut sprites = SpriteBatchRenderer::new(&gpu.device, OffscreenTarget::FORMAT);
    let mut encoder = gpu
        .device
        .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    encode_clear(
        &mut encoder,
        target.view(),
        &depth,
        ClearOperations::default(),
    );
    let whole = Mat4::from_scale(glam::Vec3::splat(4.0));
    let [r, g, b] = BEHIND;
    sprites.begin_submission();
    sprites
        .draw(
            &gpu.device,
            &gpu.queue,
            &mut encoder,
            target.view(),
            &depth,
            &textures,
            white,
            Mat4::IDENTITY,
            SpriteDepth::Ignore,
            &[
                SpriteInstance::new(whole, [r, g, b, 1.0]),
                front(SpriteInstance::new(whole, FRONT)),
            ],
        )
        .expect("two sprites fit the batch");
    let readback = target
        .copy_to_buffer(&gpu.device, &mut encoder)
        .expect("the target copies back");
    gpu.queue.submit([encoder.finish()]);
    let pixels = readback
        .read_rgba8(&gpu.device)
        .expect("the frame reads back");
    let middle = ((SIZE / 2) * SIZE + SIZE / 2) as usize * 4;
    Some(std::array::from_fn(|channel| {
        f32::from(pixels[middle + channel])
    }))
}

/// What the target stores for a linear value.
fn stored(linear: f32) -> f32 {
    let encoded = if linear <= 0.003_130_8 {
        linear * 12.92
    } else {
        linear.powf(1.0 / 2.4).mul_add(1.055, -0.055)
    };
    encoded * 255.0
}

fn assert_shows(seen: [f32; 3], expected: [f32; 3]) {
    for (seen, expected) in seen.into_iter().zip(expected.map(stored)) {
        assert!(
            (seen - expected).abs() <= TOLERANCE,
            "{seen} is not {expected}"
        );
    }
}

#[test]
fn a_covering_sprite_takes_away_as_much_as_it_puts_there() {
    let Some(seen) = over_what_is_behind(|sprite| sprite) else {
        return;
    };
    let alpha = FRONT[3];
    assert_shows(
        seen,
        std::array::from_fn(|c| FRONT[c].mul_add(alpha, BEHIND[c] * (1.0 - alpha))),
    );
}

#[test]
fn an_added_sprite_only_brightens() {
    let Some(seen) = over_what_is_behind(SpriteInstance::added) else {
        return;
    };
    assert_shows(
        seen,
        std::array::from_fn(|c| FRONT[c].mul_add(FRONT[3], BEHIND[c])),
    );
}
