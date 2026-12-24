use super::{ModelVertex, faces::Faces, gpu::influence_layout, instance::ModelInstance};
use crate::{DepthTarget, WorldTarget, surroundings::SurroundingsGpu};

pub(super) fn layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("Imported model layout"),
        entries: &layout_entries(),
    })
}

pub(super) fn layout_entries() -> [wgpu::BindGroupLayoutEntry; 17] {
    let [sky, sky_sampler, surroundings] = SurroundingsGpu::layout_entries();
    [
        wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        },
        texture(1),
        sampler(2),
        wgpu::BindGroupLayoutEntry {
            binding: 3,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Depth,
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        },
        wgpu::BindGroupLayoutEntry {
            binding: 4,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison),
            count: None,
        },
        texture(5),
        sampler(6),
        texture(7),
        sampler(8),
        wgpu::BindGroupLayoutEntry {
            binding: 9,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Depth,
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        },
        sky,
        sky_sampler,
        surroundings,
        texture(13),
        sampler(14),
        texture(15),
        sampler(16),
    ]
}

const fn texture(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    }
}

const fn sampler(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
        count: None,
    }
}

// An instance has 3 to 10 and a skinned mesh's influences 11 and 12.
const VERTEX_ATTRIBUTES: [wgpu::VertexAttribute; 4] =
    wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x2, 13 => Float32x4];

static VERTEX_BUFFERS: [Option<wgpu::VertexBufferLayout<'static>>; 3] = [
    Some(wgpu::VertexBufferLayout {
        array_stride: std::mem::size_of::<ModelVertex>() as u64,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &VERTEX_ATTRIBUTES,
    }),
    Some(ModelInstance::layout()),
    Some(influence_layout()),
];

/// What color and shadow pipelines both read. Only a skinned mesh has the last.
pub(super) fn vertex_buffers(
    skinned: bool,
) -> &'static [Option<wgpu::VertexBufferLayout<'static>>] {
    &VERTEX_BUFFERS[..2 + usize::from(skinned)]
}

pub(super) const fn vertex_entry(skinned: bool) -> &'static str {
    if skinned { "vs_skinned" } else { "vs_main" }
}

/// What a model is being drawn as.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(super) enum Look {
    Seen(Faces),
    /// A flat color where something stands in front.
    Occluded,
}

pub(super) fn create(
    device: &wgpu::Device,
    target: WorldTarget,
    layout: &wgpu::BindGroupLayout,
    look: Look,
    joints: Option<&wgpu::BindGroupLayout>,
) -> wgpu::RenderPipeline {
    let occluded = look == Look::Occluded;
    let (cull_mode, fragment) = match look {
        Look::Seen(Faces { cull, cut: false }) => (cull, "fs_main"),
        Look::Seen(Faces { cull, cut: true }) => (cull, "fs_cut"),
        Look::Occluded => (None, "fs_occluded"),
    };
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("Imported model shader"),
        source: wgpu::ShaderSource::Wgsl(
            [
                include_str!("../surroundings/surroundings.wgsl"),
                include_str!("../world_effects.wgsl"),
                include_str!("../material.wgsl"),
                &super::gpu::skin_shader(device),
                include_str!("model.wgsl"),
            ]
            .concat()
            .into(),
        ),
    });
    let groups = [Some(layout), joints];
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("Imported model pipeline layout"),
        bind_group_layouts: &groups[..=usize::from(joints.is_some())],
        immediate_size: 0,
    });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("Imported model pipeline"),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some(vertex_entry(joints.is_some())),
            buffers: vertex_buffers(joints.is_some()),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some(fragment),
            targets: &[Some(wgpu::ColorTargetState {
                format: target.format,
                blend: if occluded {
                    Some(wgpu::BlendState::ALPHA_BLENDING)
                } else {
                    None
                },
                write_mask: wgpu::ColorWrites::ALL,
            })],
            compilation_options: wgpu::PipelineCompilationOptions::default(),
        }),
        primitive: wgpu::PrimitiveState {
            cull_mode,
            ..Default::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DepthTarget::FORMAT,
            depth_write_enabled: Some(!occluded),
            depth_compare: Some(if occluded {
                wgpu::CompareFunction::Greater
            } else {
                wgpu::CompareFunction::Less
            }),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: target.multisample(),
        multiview_mask: None,
        cache: None,
    })
}
