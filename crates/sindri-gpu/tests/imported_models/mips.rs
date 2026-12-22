//! A fine texture drawn small settles to its average instead of a pattern of
//! whichever texels the pixels happened to land on.

use super::{
    Arc, ClearOperations, DepthTarget, FrameCamera, FrameTarget, GpuContext, Mat4, ModelImage,
    OffscreenTarget, RenderModel, TexturedCubeRenderer, Vec3, encode_clear, gpu, resource,
};

const SIDE: u32 = 64;

/// The brightness of the pixels inside a panel covered in one-texel checks,
/// each pixel spanning many of them.
fn distant_checks(gpu: &GpuContext, mip_filter: Option<wgpu::MipmapFilterMode>) -> Vec<u8> {
    let mut data = resource().data().clone();
    data.images = vec![ModelImage {
        width: SIDE,
        height: SIDE,
        rgba: (0..SIDE * SIDE)
            .flat_map(|index| {
                let light = (index % SIDE + index / SIDE).is_multiple_of(2);
                let value = if light { 255 } else { 0 };
                [value, value, value, 255]
            })
            .collect(),
        wrap_s: wgpu::AddressMode::Repeat,
        wrap_t: wgpu::AddressMode::Repeat,
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        mip_filter,
    }];
    for vertex in &mut data.meshes[0][0].vertices {
        vertex.uv = [vertex.position[0] * 7.3, vertex.position[1] * 7.3];
    }
    let asset = Arc::new(RenderModel::new(data).unwrap());
    let target = OffscreenTarget::new(&gpu.device, 64, 64).unwrap();
    let depth = DepthTarget::new(&gpu.device, 64, 64);
    let mut renderer = TexturedCubeRenderer::new(&gpu.device, OffscreenTarget::FORMAT);
    renderer.begin_submission();
    let mut encoder = gpu
        .device
        .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    encode_clear(
        &mut encoder,
        target.view(),
        &depth,
        ClearOperations::default(),
    );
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
    // The first panel spans about x 6..26, y 16..48.
    (20..44)
        .flat_map(|y| (9..23).map(move |x| (y * 64 + x) * 4))
        .map(|at| pixels[at])
        .collect()
}

#[test]
fn a_fine_texture_drawn_small_is_its_average() {
    let Some(gpu) = gpu() else { return };
    let spread = |pixels: &[u8]| pixels.iter().max().unwrap() - pixels.iter().min().unwrap();

    let full_size = distant_checks(&gpu, None);
    assert!(
        spread(&full_size) > 60,
        "without smaller copies this is noise: {full_size:?}"
    );
    let smooth = distant_checks(&gpu, Some(wgpu::MipmapFilterMode::Linear));
    assert!(spread(&smooth) < 4, "still a pattern: {smooth:?}");
    // Half black and half white, averaged as light rather than as bytes.
    assert!(
        smooth.iter().all(|&value| value.abs_diff(188) < 6),
        "{smooth:?}"
    );
}
