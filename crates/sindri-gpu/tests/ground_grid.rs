//! The authoring grid lies on the ground, and behind what stands on it.

use glam::Vec3;
use sindri_gpu::{GpuContext, GpuRequestOptions};
use sindri_render::{
    ClearOperations, DepthTarget, DrawContext, GroundGridRenderer, OffscreenTarget,
    PerspectiveCamera, Texture2D, TextureRegistry, TexturedCubeRenderer, encode_clear,
};

const SIZE: u32 = 128;

/// A frame seen from `eye`, looking level or down at the origin, with or
/// without a cube there and the grid.
fn frame(gpu: &GpuContext, eye: Vec3, cube: bool, grid: bool) -> Vec<u8> {
    let target = OffscreenTarget::new(&gpu.device, SIZE, SIZE).unwrap();
    let depth = DepthTarget::new(&gpu.device, SIZE, SIZE);
    let mut textures = TextureRegistry::new(&gpu.device, &gpu.queue);
    let texture = textures.insert(
        Texture2D::checkerboard(
            &gpu.device,
            &gpu.queue,
            "cube",
            8,
            2,
            [[200, 90, 40, 255]; 2],
        )
        .unwrap(),
    );
    let view_projection = PerspectiveCamera {
        eye,
        target: Vec3::ZERO,
        up: Vec3::Y,
        vertical_fov_radians: std::f32::consts::FRAC_PI_4,
        near: 0.1,
        far: 100.0,
    }
    .view_projection(1.0);
    let mut encoder = gpu
        .device
        .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    encode_clear(
        &mut encoder,
        target.view(),
        &depth,
        ClearOperations::default(),
    );
    if cube {
        TexturedCubeRenderer::new(&gpu.device, OffscreenTarget::FORMAT).encode(
            DrawContext {
                device: &gpu.device,
                queue: &gpu.queue,
                textures: &textures,
                texture,
            },
            &mut encoder,
            target.view(),
            &depth,
            view_projection,
        );
    }
    if grid {
        GroundGridRenderer::new(&gpu.device, OffscreenTarget::FORMAT).encode(
            &gpu.device,
            &mut encoder,
            target.view(),
            &depth,
            view_projection,
            0.5,
        );
    }
    let readback = target.copy_to_buffer(&gpu.device, &mut encoder).unwrap();
    gpu.queue.submit([encoder.finish()]);
    readback.read_rgba8(&gpu.device).unwrap()
}

/// Which pixels the grid changed, as rows and columns.
fn changed(before: &[u8], after: &[u8]) -> Vec<(u32, u32)> {
    (0..SIZE * SIZE)
        .filter(|pixel| {
            let at = *pixel as usize * 4;
            before[at..at + 3] != after[at..at + 3]
        })
        .map(|pixel| (pixel / SIZE, pixel % SIZE))
        .collect()
}

#[test]
fn the_grid_lies_on_the_ground_and_behind_what_stands_there() {
    let instance = wgpu::Instance::default();
    let options = GpuRequestOptions::default();
    let gpu = match pollster::block_on(GpuContext::request(&instance, None, &options)) {
        Ok(gpu) => gpu,
        Err(error) => {
            assert!(
                std::env::var_os("SINDRI_REQUIRE_GPU").is_none(),
                "SINDRI_REQUIRE_GPU is set but no adapter could be requested: {error}"
            );
            return;
        }
    };
    let above = Vec3::new(0.0, 4.0, 4.0);
    let ground = changed(
        &frame(&gpu, above, false, false),
        &frame(&gpu, above, false, true),
    );
    let middle =
        |&(row, column): &(u32, u32)| row.abs_diff(SIZE / 2) < 6 && column.abs_diff(SIZE / 2) < 6;
    assert!(ground.iter().any(middle), "both axes cross in the middle");
    assert!(
        ground.len() < (SIZE * SIZE) as usize / 2,
        "lines, not a sheet"
    );

    let behind = changed(
        &frame(&gpu, above, true, false),
        &frame(&gpu, above, true, true),
    );
    assert!(!behind.is_empty());
    assert!(!behind.iter().any(middle), "the cube is in front of it");

    // Low down, the horizon is near the middle and there is no ground above.
    let low = Vec3::new(0.0, 0.5, 8.0);
    let seen = changed(
        &frame(&gpu, low, false, false),
        &frame(&gpu, low, false, true),
    );
    assert!(!seen.is_empty());
    assert!(
        seen.iter().all(|(row, _)| *row > SIZE / 3),
        "none in the sky"
    );
}
