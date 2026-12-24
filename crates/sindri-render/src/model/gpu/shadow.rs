//! Imported casters reuse color geometry, hierarchy, images and sampler policy.

use super::{CachedModel, InstanceBuffers, ModelInstance, ModelRenderer, drawable_worlds};
use crate::{
    ModelRenderError, ModelSurface, PassEncoder, PassTarget,
    model::{
        PosedModel,
        faces::Faces,
        pipeline::{vertex_buffers, vertex_entry},
    },
    shadow::ShadowMap,
};
use glam::Mat4;
use std::collections::HashMap;

#[derive(Debug)]
pub(super) struct ShadowRenderer {
    /// One for each way a model has cast so far, skinned or not.
    pipelines: HashMap<(Faces, bool), wgpu::RenderPipeline>,
    layout: wgpu::BindGroupLayout,
    slots: Vec<Slot>,
    instances: InstanceBuffers,
    next: usize,
}

#[derive(Debug)]
struct Slot {
    uniform: wgpu::Buffer,
    binding: Option<((usize, usize), wgpu::BindGroup)>,
}

#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
#[repr(C)]
struct Uniform {
    light_projection: [[f32; 4]; 4],
    base_color: [f32; 4],
    surface: [f32; 4],
}

#[derive(Clone, Copy)]
pub(crate) struct ModelShadowDraw<'a> {
    pub worlds: &'a [Mat4],
    pub projection: Mat4,
    pub target: &'a wgpu::TextureView,
    pub material: Option<crate::MaterialFactors>,
    pub sidedness: crate::MaterialSidedness,
}

fn pipeline(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    faces: Faces,
    joints: Option<&wgpu::BindGroupLayout>,
) -> wgpu::RenderPipeline {
    let groups = [Some(layout), joints];
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("Imported model shadow shader"),
        source: wgpu::ShaderSource::Wgsl(
            [
                &super::joints::skin_shader(device),
                include_str!("shadow.wgsl"),
            ]
            .concat()
            .into(),
        ),
    });
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("Imported model shadow pipeline layout"),
        bind_group_layouts: &groups[..=usize::from(joints.is_some())],
        immediate_size: 0,
    });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("Imported model shadow pipeline"),
        layout: Some(&pipeline_layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some(vertex_entry(joints.is_some())),
            buffers: vertex_buffers(joints.is_some()),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
        },
        // Depth is all there is to write, so a surface with nothing to cut out
        // of it needs no shader for its pixels.
        fragment: faces.cut.then(|| wgpu::FragmentState {
            module: &shader,
            entry_point: Some("fs_main"),
            targets: &[],
            compilation_options: wgpu::PipelineCompilationOptions::default(),
        }),
        primitive: wgpu::PrimitiveState {
            cull_mode: faces.cull,
            ..Default::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: ShadowMap::FORMAT,
            depth_write_enabled: Some(true),
            depth_compare: Some(wgpu::CompareFunction::Less),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState {
                constant: 2,
                slope_scale: 2.0,
                clamp: 0.0,
            },
        }),
        multisample: wgpu::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    })
}

impl ShadowRenderer {
    pub(super) fn new(device: &wgpu::Device) -> Self {
        // The depth-only shader uses color/alpha bindings, never the map it
        // writes. Sharing the receiving layout would create a read/write hazard.
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Imported model shadow layout"),
            entries: &super::super::pipeline::layout_entries()[..3],
        });
        Self {
            pipelines: HashMap::new(),
            layout,
            slots: Vec::new(),
            instances: InstanceBuffers::default(),
            next: 0,
        }
    }

    pub(super) fn begin_submission(&mut self, cache: &HashMap<usize, CachedModel>) {
        self.next = 0;
        self.instances.begin_submission();
        for slot in &mut self.slots {
            if slot
                .binding
                .as_ref()
                .is_some_and(|((key, _), _)| !cache.contains_key(key))
            {
                slot.binding = None;
            }
        }
    }

    fn reserve(&mut self, device: &wgpu::Device) -> usize {
        if self.next == self.slots.len() {
            self.slots.push(Slot {
                uniform: device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("Imported model shadow uniform"),
                    size: std::mem::size_of::<Uniform>() as u64,
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                }),
                binding: None,
            });
        }
        let index = self.next;
        self.next += 1;
        index
    }
}

impl ModelRenderer {
    pub(crate) fn encode_shadow(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut impl PassEncoder,
        model: PosedModel<'_>,
        draw: ModelShadowDraw<'_>,
    ) -> Result<(), ModelRenderError> {
        let worlds = drawable_worlds(draw.worlds)?;
        if worlds.is_empty() {
            return Ok(());
        }
        let asset = model.asset;
        let key = self.ensure_cached(device, queue, asset)?;
        let fallback = ModelSurface::default();
        for placed in asset.placed(model.pose) {
            let instances = ModelInstance::collect(&worlds, placed.transform)?;
            if instances.is_empty() {
                continue;
            }
            let (instance_buffer, count) =
                self.shadow.instances.write(device, queue, &instances)?;
            let joints = self.joint_group(device, queue, placed.joints.as_deref())?;
            let cached = &self.cache[&key];
            for (index, primitive) in asset.data().meshes[placed.mesh].iter().enumerate() {
                let surface = primitive
                    .material
                    .map_or(&fallback, |i| &asset.data().surfaces[i]);
                let texture = cached.images.indices(surface)[0];
                // Reserve independent shadow slots: queue writes occur before
                // submission, so color writes must never overwrite these.
                let next = self.shadow.reserve(device);
                let layout = &self.shadow.layout;
                let double_sided = draw.sidedness.resolve(surface.double_sided);
                let holes = surface.alpha_cutoff.is_some();
                let faces = Faces::of(&instances, double_sided, holes, joints.is_some());
                let skin = self.joints.as_ref().filter(|_| joints.is_some());
                let pipeline = self
                    .shadow
                    .pipelines
                    .entry((faces, joints.is_some()))
                    .or_insert_with(|| {
                        let skin = skin.map(super::joints::JointBuffers::layout);
                        pipeline(device, layout, faces, skin)
                    });
                let slot = &mut self.shadow.slots[next];
                queue.write_buffer(
                    &slot.uniform,
                    0,
                    bytemuck::bytes_of(&Uniform {
                        light_projection: draw.projection.to_cols_array_2d(),
                        base_color: draw
                            .material
                            .map_or(surface.base_color, |factors| factors.base_color),
                        surface: [
                            surface.alpha_cutoff.unwrap_or(-1.0),
                            f32::from(double_sided),
                            0.0,
                            0.0,
                        ],
                    }),
                );
                if slot
                    .binding
                    .as_ref()
                    .is_none_or(|(id, _)| *id != (key, texture))
                {
                    slot.binding = Some((
                        (key, texture),
                        binding(device, layout, &slot.uniform, cached, texture),
                    ));
                }
                let geometry = &cached.meshes[placed.mesh][index];
                let started = encoder.draw_onto(
                    "Imported model shadow",
                    PassTarget::shadow(draw.target),
                    |pass| {
                        pass.set_pipeline(pipeline);
                        geometry.bind_joints(pass, joints.as_ref());
                        if let Some((_, group)) = &slot.binding {
                            pass.set_bind_group(0, group, &[]);
                        }
                        pass.set_vertex_buffer(0, geometry.vertex.slice(..));
                        pass.set_vertex_buffer(1, instance_buffer.slice(..));
                        pass.set_index_buffer(geometry.index.slice(..), geometry.format);
                        pass.draw_indexed(0..geometry.count, 0, 0..count);
                    },
                );
                self.draw_stats
                    .record_draw(started, std::mem::size_of::<Uniform>());
            }
        }
        Ok(())
    }
}

fn binding(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    uniform: &wgpu::Buffer,
    cached: &CachedModel,
    texture: usize,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("Imported model shadow draw"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::TextureView(&cached.images.images[texture].color),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::Sampler(&cached.images.images[texture].sampler),
            },
        ],
    })
}
