//! A world drawn with several samples a pixel, and settling it into one.

use crate::{
    DepthTarget, WorldTarget,
    fullscreen::{Fullscreen, Reads},
};

/// What a multisampled world is drawn into. Held between frames, because it is
/// the largest pair of textures a frame uses.
pub(super) struct Smooth {
    color: wgpu::TextureView,
    depth: DepthTarget,
    settle: Fullscreen,
}

impl Smooth {
    pub(super) fn new(device: &wgpu::Device, (width, height): (u32, u32)) -> Self {
        let target = WorldTarget::hdr(true);
        let color = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Sindri multisampled world"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: target.samples,
            dimension: wgpu::TextureDimension::D2,
            format: target.format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        Self {
            color: color.create_view(&wgpu::TextureViewDescriptor::default()),
            depth: DepthTarget::with_samples(device, width, height, target.samples),
            settle: Fullscreen::with_depth(
                device,
                "Sindri multisample settle",
                include_str!("smooth.wgsl"),
                "fs_settle",
                target.format,
                &[Reads::Samples, Reads::DepthSamples],
            ),
        }
    }

    pub(super) const fn matches(&self, (width, height): (u32, u32)) -> bool {
        self.depth.width() == width && self.depth.height() == height
    }

    pub(super) const fn target(&self) -> (&wgpu::TextureView, &DepthTarget) {
        (&self.color, &self.depth)
    }

    /// Writes one color and one depth a pixel to `scene` and `depth`.
    pub(super) fn settle(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        scene: &wgpu::TextureView,
        depth: &DepthTarget,
    ) {
        self.settle.run_with_depth(
            device,
            encoder,
            (scene, Some(depth)),
            &[
                wgpu::BindingResource::TextureView(&self.color),
                wgpu::BindingResource::TextureView(self.depth.view()),
            ],
        );
    }
}
