//! Corners darkened from the depth buffer, at half the picture's size.

use glam::Mat4;

use super::OcclusionSettings;
use crate::{
    DepthTarget, FrameCamera,
    fullscreen::{Fullscreen, Reads, uniform},
};

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

pub(super) struct Occlusion {
    find: Fullscreen,
    blur: Fullscreen,
    rough: wgpu::TextureView,
    smooth: wgpu::TextureView,
    size: (u32, u32),
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Scene {
    from_clip: [[f32; 4]; 4],
    to_clip: [[f32; 4]; 4],
    eye: [f32; 4],
    shape: [f32; 4],
}

impl Occlusion {
    pub(super) fn new(device: &wgpu::Device, size: (u32, u32)) -> Self {
        let target = |label| {
            device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some(label),
                    size: wgpu::Extent3d {
                        width: (size.0 / 2).max(1),
                        height: (size.1 / 2).max(1),
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: FORMAT,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                        | wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                })
                .create_view(&wgpu::TextureViewDescriptor::default())
        };
        Self {
            find: Fullscreen::new(
                device,
                "Sindri occlusion",
                include_str!("occlusion.wgsl"),
                "fs_occlusion",
                FORMAT,
                &[Reads::Uniform, Reads::Depth],
            ),
            blur: Fullscreen::new(
                device,
                "Sindri occlusion blur",
                include_str!("occlusion_blur.wgsl"),
                "fs_blur",
                FORMAT,
                &[Reads::Picture, Reads::Depth],
            ),
            rough: target("Sindri rough occlusion"),
            smooth: target("Sindri occlusion"),
            size,
        }
    }

    pub(super) const fn matches(&self, size: (u32, u32)) -> bool {
        self.size.0 == size.0 && self.size.1 == size.1
    }

    pub(super) const fn view(&self) -> &wgpu::TextureView {
        &self.smooth
    }

    /// Whether a camera's depth can be turned back into places in the world.
    pub(super) fn readable(camera: FrameCamera) -> Option<Mat4> {
        let inverse = camera.view_projection.inverse();
        (camera.view_projection.determinant() != 0.0 && inverse.is_finite()).then_some(inverse)
    }

    pub(super) fn run(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        depth: &DepthTarget,
        (camera, from_clip): (FrameCamera, Mat4),
        settings: OcclusionSettings,
    ) {
        let scene = uniform(
            device,
            "Sindri occlusion camera",
            &Scene {
                from_clip: from_clip.to_cols_array_2d(),
                to_clip: camera.view_projection.to_cols_array_2d(),
                eye: camera.position.extend(0.0).to_array(),
                shape: [settings.radius, settings.strength, 0.0, 0.0],
            },
        );
        let depth = wgpu::BindingResource::TextureView(depth.view());
        self.find.run(
            device,
            encoder,
            &self.rough,
            &[scene.as_entire_binding(), depth.clone()],
        );
        self.blur.run(
            device,
            encoder,
            &self.smooth,
            &[wgpu::BindingResource::TextureView(&self.rough), depth],
        );
    }
}
