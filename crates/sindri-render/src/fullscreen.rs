//! One picture made from others: a triangle over the whole target.

use crate::{DepthTarget, WorldTarget};

/// The vertex half every full-screen shader here starts with. `uv` runs from
/// the top left, as a texture's does.
pub(crate) const VERTEX: &str = r"
struct Screen { @builtin(position) clip: vec4<f32>, @location(0) uv: vec2<f32>, }
@vertex fn vs_fullscreen(@builtin(vertex_index) index: u32) -> Screen {
    let x = f32(i32(index) / 2) * 4.0 - 1.0;
    let y = f32(i32(index) & 1) * 4.0 - 1.0;
    var out: Screen;
    out.clip = vec4<f32>(x, y, 0.0, 1.0);
    out.uv = vec2<f32>((x + 1.0) * 0.5, 1.0 - (y + 1.0) * 0.5);
    return out;
}
";

/// What a full-screen pass reads, in binding order.
#[derive(Clone, Copy)]
pub(crate) enum Reads {
    Uniform,
    Picture,
    Depth,
    Sampler,
    /// A picture and a depth buffer with several samples a pixel.
    Samples,
    DepthSamples,
}

#[derive(Debug)]
pub(crate) struct Fullscreen {
    label: &'static str,
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
}

impl Fullscreen {
    pub(crate) fn new(
        device: &wgpu::Device,
        label: &'static str,
        shader: &str,
        entry: &str,
        target: impl Into<WorldTarget>,
        reads: &[Reads],
    ) -> Self {
        Self::build(device, label, (shader, entry), target.into(), reads, false)
    }

    /// One whose shader answers a depth as well, written over whatever
    /// [`Self::run_with_depth`] is given.
    pub(crate) fn with_depth(
        device: &wgpu::Device,
        label: &'static str,
        shader: &str,
        entry: &str,
        target: impl Into<WorldTarget>,
        reads: &[Reads],
    ) -> Self {
        Self::build(device, label, (shader, entry), target.into(), reads, true)
    }

    fn build(
        device: &wgpu::Device,
        label: &'static str,
        (shader, entry): (&str, &str),
        target: WorldTarget,
        reads: &[Reads],
        writes_depth: bool,
    ) -> Self {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some(label),
            source: wgpu::ShaderSource::Wgsl(format!("{VERTEX}{shader}").into()),
        });
        let entries: Vec<_> = (0..)
            .zip(reads)
            .map(|(at, read)| entry_for(at, *read))
            .collect();
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some(label),
            entries: &entries,
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some(label),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(label),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_fullscreen"),
                buffers: &[],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some(entry),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(target.format.into())],
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: writes_depth.then(|| wgpu::DepthStencilState {
                format: DepthTarget::FORMAT,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Always),
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: target.multisample(),
            multiview_mask: None,
            cache: None,
        });
        Self {
            label,
            pipeline,
            layout,
        }
    }

    /// Replaces everything in `target`.
    pub(crate) fn run(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        resources: &[wgpu::BindingResource<'_>],
    ) {
        self.run_with_depth(device, encoder, (target, None), resources);
    }

    pub(crate) fn run_with_depth(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        (target, depth): (&wgpu::TextureView, Option<&DepthTarget>),
        resources: &[wgpu::BindingResource<'_>],
    ) {
        let entries: Vec<_> = (0..)
            .zip(resources)
            .map(|(binding, resource)| wgpu::BindGroupEntry {
                binding,
                resource: resource.clone(),
            })
            .collect();
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(self.label),
            layout: &self.layout,
            entries: &entries,
        });
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some(self.label),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: depth.map(|depth| wgpu::RenderPassDepthStencilAttachment {
                view: depth.view(),
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(1.0),
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            ..Default::default()
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &group, &[]);
        pass.draw(0..3, 0..1);
    }
}

fn entry_for(binding: u32, read: Reads) -> wgpu::BindGroupLayoutEntry {
    let texture = |sample_type, view_dimension| wgpu::BindingType::Texture {
        sample_type,
        view_dimension,
        multisampled: false,
    };
    let samples = |sample_type| wgpu::BindingType::Texture {
        sample_type,
        view_dimension: wgpu::TextureViewDimension::D2,
        multisampled: true,
    };
    let color = wgpu::TextureSampleType::Float { filterable: true };
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: match read {
            Reads::Uniform => wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            Reads::Picture => texture(color, wgpu::TextureViewDimension::D2),
            Reads::Depth => texture(
                wgpu::TextureSampleType::Depth,
                wgpu::TextureViewDimension::D2,
            ),
            Reads::Samples => samples(wgpu::TextureSampleType::Float { filterable: false }),
            Reads::DepthSamples => samples(wgpu::TextureSampleType::Depth),
            Reads::Sampler => wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
        },
        count: None,
    }
}

/// A uniform buffer holding `contents`, for a pass whose settings change rarely
/// or must not share a buffer with another in the same submission.
pub(crate) fn uniform<T: bytemuck::Pod>(
    device: &wgpu::Device,
    label: &str,
    contents: &T,
) -> wgpu::Buffer {
    use wgpu::util::DeviceExt;
    device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some(label),
        contents: bytemuck::bytes_of(contents),
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
    })
}
