//! What a whole frame's world shares: its format, and what surrounds it.

use super::{TexturedCubeRenderer, pipeline::create_pipelines};
use crate::{FrameCamera, Surroundings, TextureRegistry};

impl TexturedCubeRenderer {
    /// The format the next draws go into, or `None` for the host's own,
    /// rebuilding the pipelines when it is not the one they were made for.
    pub(crate) fn set_format(
        &mut self,
        device: &wgpu::Device,
        format: Option<wgpu::TextureFormat>,
    ) {
        let format = format.unwrap_or(self.host_format);
        if self.format != format {
            self.format = format;
            self.pipeline = create_pipelines(device, format, &self.bind_group_layout);
            self.models.set_format(device, format);
        }
    }

    /// Readies what the frame's surfaces reflect, and draws the sky behind
    /// them where there is one to see.
    pub(crate) fn begin_world(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        textures: &TextureRegistry,
        (surroundings, camera): (&Surroundings, Option<FrameCamera>),
    ) {
        let softness = self.shadow_settings.softness;
        if self
            .surroundings
            .prepare(device, queue, encoder, textures, surroundings, softness)
        {
            self.invalidate_bindings();
        }
        if let Some(camera) = camera {
            let target = (target, self.format);
            self.surroundings
                .draw_sky(device, encoder, target, textures, surroundings, camera);
        }
    }
}
