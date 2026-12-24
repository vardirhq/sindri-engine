//! A vertex color multiplies the surface's own, and its alpha its emission.

use std::sync::Arc;

use glam::{Mat4, Vec3};
use sindri_render::{
    ClearOperations, DepthTarget, FrameCamera, FrameTarget, OffscreenTarget, RenderModel,
    TexturedCubeRenderer, encode_clear,
};

use super::{gpu, resource};

/// The middle of the first test's right-hand quad, whose surface is pure
/// green, with every vertex colored `color` and the surface giving off
/// `emissive`.
fn drawn(gpu: &sindri_gpu::GpuContext, color: [f32; 4], emissive: [f32; 3]) -> [u8; 4] {
    let mut data = resource().data().clone();
    for vertex in &mut data.meshes[1][0].vertices {
        vertex.color = color;
    }
    data.surfaces[1].emissive = emissive;
    let asset = Arc::new(RenderModel::new(data).unwrap());
    let target = OffscreenTarget::new(&gpu.device, 64, 64).unwrap();
    let depth = DepthTarget::new(&gpu.device, 64, 64);
    let mut renderer = TexturedCubeRenderer::new(&gpu.device, OffscreenTarget::FORMAT);
    let mut encoder = gpu
        .device
        .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    encode_clear(
        &mut encoder,
        target.view(),
        &depth,
        ClearOperations::default(),
    );
    renderer.begin_submission();
    renderer
        .encode_model(
            &gpu.device,
            &gpu.queue,
            &mut encoder,
            FrameTarget {
                color: target.view(),
                depth: &depth,
                overlay: None,
            },
            &asset,
            (
                Mat4::from_translation(Vec3::Z * 0.2),
                FrameCamera {
                    view_projection: Mat4::IDENTITY,
                    position: Vec3::Z * 5.0,
                },
            ),
        )
        .unwrap();
    let readback = target.copy_to_buffer(&gpu.device, &mut encoder).unwrap();
    gpu.queue.submit([encoder.finish()]);
    let pixels = readback.read_rgba8(&gpu.device).unwrap();
    let at = (32 * 64 + 48) * 4;
    pixels[at..at + 4].try_into().unwrap()
}

#[test]
fn a_vertex_color_multiplies_the_surface() {
    let Some(gpu) = gpu() else { return };
    let plain = drawn(&gpu, [1.0; 4], [0.0; 3]);
    assert_eq!(plain, [0, 255, 0, 255], "white leaves the surface alone");
    let half = drawn(&gpu, [1.0, 0.5, 1.0, 1.0], [0.0; 3]);
    assert!(
        (180..=195).contains(&half[1]),
        "linear half is sRGB 188: {half:?}"
    );
    assert_eq!([half[0], half[2]], [0, 0]);
}

#[test]
fn a_vertex_alpha_scales_the_emission_and_not_the_opacity() {
    let Some(gpu) = gpu() else { return };
    let glowing = drawn(&gpu, [1.0; 4], [0.5, 0.0, 0.0]);
    assert!((180..=195).contains(&glowing[0]), "{glowing:?}");
    let dark = drawn(&gpu, [1.0, 1.0, 1.0, 0.0], [0.5, 0.0, 0.0]);
    assert_eq!(dark, [0, 255, 0, 255]);
}
