mod images;
mod joints;
mod mips;
mod shadow;
pub(crate) use shadow::ModelShadowDraw;

use std::{
    collections::HashMap,
    sync::{Arc, Weak},
};

use glam::{Mat4, Vec3};
use images::{ModelTexture, ModelTextures};
pub(super) use joints::influence_layout;
use wgpu::util::DeviceExt;

use super::{
    ModelCacheStats, ModelIndexData, ModelRenderError, ModelSurface, PosedModel, RenderModel,
    instance::{InstanceBuffers, ModelInstance},
    pipeline, validate,
};
use crate::{
    FogSettings, FrameCamera, FrameTarget, ShadowSettings, WorldLighting, shadow::ShadowMap,
    surroundings::SurroundingsGpu,
};

#[derive(Clone, Copy)]
pub(crate) struct ModelDraw<'a> {
    pub worlds: &'a [Mat4],
    pub camera: FrameCamera,
    pub lighting: WorldLighting,
    pub surroundings: &'a SurroundingsGpu,
    pub shadow_map: &'a ShadowMap,
    pub local_shadow_map: &'a ShadowMap,
    pub light_view_projection: Mat4,
    pub shadows: ShadowSettings,
    pub fog: FogSettings,
    pub material: Option<crate::MaterialFactors>,
    pub sidedness: crate::MaterialSidedness,
    pub occluded_color: Option<[f32; 4]>,
}

#[derive(Debug)]
pub(crate) struct ModelRenderer {
    shadow: shadow::ShadowRenderer,
    pipeline: wgpu::RenderPipeline,
    occluded: wgpu::RenderPipeline,
    skinned: Option<Skinned>,
    target: crate::WorldTarget,
    layout: wgpu::BindGroupLayout,
    cache: HashMap<usize, CachedModel>,
    image_cache: HashMap<usize, Arc<ModelTextures>>,
    slots: Vec<Slot>,
    instances: InstanceBuffers,
    next: usize,
    stats: ModelCacheStats,
    draw_stats: crate::MeshDrawStats,
}

/// What only a skinned mesh needs, made when the first one is drawn.
#[derive(Debug)]
struct Skinned {
    joints: joints::JointBuffers,
    pipeline: wgpu::RenderPipeline,
    occluded: wgpu::RenderPipeline,
    shadow: wgpu::RenderPipeline,
}

#[derive(Debug)]
struct CachedModel {
    owner: Weak<RenderModel>,
    meshes: Vec<Vec<Geometry>>,
    images: Arc<ModelTextures>,
}

#[derive(Debug)]
struct Geometry {
    vertex: wgpu::Buffer,
    /// Which joints move each vertex, for a mesh a skin can move.
    influences: Option<wgpu::Buffer>,
    index: wgpu::Buffer,
    count: u32,
    format: wgpu::IndexFormat,
}

#[derive(Debug)]
struct Slot {
    uniform: wgpu::Buffer,
    binding: Option<((usize, [usize; 5]), wgpu::BindGroup)>,
}

#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
#[repr(C)]
struct Uniform {
    view_projection: [[f32; 4]; 4],
    base_color: [f32; 4],
    surface: [f32; 4],
    ambient: [f32; 4],
    direction: [f32; 4],
    light: [f32; 4],
    eye: [f32; 4],
    light_view_projection: [[f32; 4]; 4],
    shadow: [f32; 4],
    fog_color: [f32; 4],
    fog_params: [f32; 4],
    emissive: [f32; 4],
    local_lights: [crate::lighting::LocalLightUniform; crate::MAX_LOCAL_LIGHTS],
    occluded_color: [f32; 4],
    local_shadow_projection: [[f32; 4]; 4],
    local_shadow: [f32; 4],
}

impl ModelRenderer {
    pub(crate) fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let layout = pipeline::layout(device);
        let pipeline = pipeline::create(device, format.into(), &layout, false, None);
        let occluded = pipeline::create(device, format.into(), &layout, true, None);
        Self {
            shadow: shadow::ShadowRenderer::new(device),
            pipeline,
            occluded,
            skinned: None,
            target: format.into(),
            layout,
            cache: HashMap::new(),
            image_cache: HashMap::new(),
            slots: Vec::new(),
            instances: InstanceBuffers::default(),
            next: 0,
            stats: ModelCacheStats::default(),
            draw_stats: crate::MeshDrawStats::default(),
        }
    }

    /// Rebuilds the pipelines for a target of another kind.
    pub(crate) fn set_target(&mut self, device: &wgpu::Device, target: crate::WorldTarget) {
        self.target = target;
        self.pipeline = pipeline::create(device, target, &self.layout, false, None);
        self.occluded = pipeline::create(device, target, &self.layout, true, None);
        // Made again when a skinned mesh is next drawn.
        self.skinned = None;
    }

    pub(crate) fn invalidate_bindings(&mut self) {
        for slot in &mut self.slots {
            slot.binding = None;
        }
    }

    pub(crate) fn begin_submission(&mut self) {
        self.next = 0;
        self.instances.begin_submission();
        if let Some(skinned) = &mut self.skinned {
            skinned.joints.begin_submission();
        }
        self.cache.retain(|_, entry| entry.owner.strong_count() > 0);
        self.image_cache.retain(|_, images| images.source_is_live());
        for slot in &mut self.slots {
            if slot
                .binding
                .as_ref()
                .is_some_and(|((key, _), _)| !self.cache.contains_key(key))
            {
                slot.binding = None;
            }
        }
        self.stats.resident_models = self.cache.len();
        self.shadow.begin_submission(&self.cache);
    }

    pub(crate) const fn stats(&self) -> ModelCacheStats {
        self.stats
    }

    pub(crate) const fn draw_stats(&self) -> crate::MeshDrawStats {
        self.draw_stats
    }

    fn ensure_cached(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        asset: &Arc<RenderModel>,
    ) -> Result<usize, ModelRenderError> {
        let key = Arc::as_ptr(asset) as usize;
        if let std::collections::hash_map::Entry::Vacant(entry) = self.cache.entry(key) {
            let meshes = upload_geometry(device, asset)?;
            let owner = RenderModel::image_owner(asset);
            let image_key = Arc::as_ptr(owner) as usize;
            let images = if let Some(images) = self.image_cache.get(&image_key) {
                Arc::clone(images)
            } else {
                let images = Arc::new(ModelTextures::upload(device, queue, owner)?);
                self.image_cache.insert(image_key, Arc::clone(&images));
                images
            };
            entry.insert(CachedModel {
                owner: Arc::downgrade(asset),
                meshes,
                images,
            });
            self.stats.uploads += 1;
            self.stats.resident_models = self.cache.len();
        }
        Ok(key)
    }

    /// Hands the joints to the GPU, if there are any.
    fn joint_group(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        joints: Option<&[Mat4]>,
    ) -> Result<Option<wgpu::BindGroup>, ModelRenderError> {
        let Some(matrices) = joints else {
            return Ok(None);
        };
        let skinned = self.skinned.get_or_insert_with(|| {
            let joints = joints::JointBuffers::new(device);
            let color = |occluded| {
                let group = Some(joints.layout());
                pipeline::create(device, self.target, &self.layout, occluded, group)
            };
            Skinned {
                pipeline: color(false),
                occluded: color(true),
                shadow: self.shadow.skinned_pipeline(device, joints.layout()),
                joints,
            }
        });
        skinned.joints.write(device, queue, matrices).map(Some)
    }

    fn color_pipeline(&self, skinned: bool, occluded: bool) -> wgpu::RenderPipeline {
        let (normal, hidden) = match &self.skinned {
            Some(own) if skinned => (&own.pipeline, &own.occluded),
            _ => (&self.pipeline, &self.occluded),
        };
        if occluded { hidden } else { normal }.clone()
    }

    pub(crate) fn encode(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        target: FrameTarget<'_>,
        model: PosedModel<'_>,
        draw: &ModelDraw<'_>,
    ) -> Result<(), ModelRenderError> {
        let worlds = drawable_worlds(draw.worlds)?;
        if worlds.is_empty() {
            return Ok(());
        }
        validate::silhouette(draw.occluded_color)?;
        let asset = model.asset;
        let key = self.ensure_cached(device, queue, asset)?;
        let fallback = ModelSurface::default();
        for placed in asset.placed(model.pose) {
            let instances = ModelInstance::collect(&worlds, placed.transform)?;
            if instances.is_empty() {
                continue;
            }
            let (instance_buffer, count) = self.instances.write(device, queue, &instances)?;
            let joints = self.joint_group(device, queue, placed.joints.as_deref())?;
            let pipeline = self.color_pipeline(joints.is_some(), draw.occluded_color.is_some());
            let cached = &self.cache[&key];
            for (index, primitive) in asset.data().meshes[placed.mesh].iter().enumerate() {
                let surface = primitive
                    .material
                    .map_or(&fallback, |i| &asset.data().surfaces[i]);
                let textures = cached.images.indices(surface);
                if self.next == self.slots.len() {
                    self.slots.push(Slot {
                        uniform: device.create_buffer(&wgpu::BufferDescriptor {
                            label: Some("Imported model draw uniform"),
                            size: std::mem::size_of::<Uniform>() as u64,
                            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                            mapped_at_creation: false,
                        }),
                        binding: None,
                    });
                }
                let slot = &mut self.slots[self.next];
                self.next += 1;
                queue.write_buffer(
                    &slot.uniform,
                    0,
                    bytemuck::bytes_of(&uniform(draw, surface, self.target)),
                );
                if slot
                    .binding
                    .as_ref()
                    .is_none_or(|(id, _)| *id != (key, textures))
                {
                    slot.binding = Some((
                        (key, textures),
                        bind(
                            device,
                            &self.layout,
                            &slot.uniform,
                            textures.map(|i| &cached.images.images[i]),
                            (draw.shadow_map, draw.local_shadow_map),
                            draw.surroundings,
                        ),
                    ));
                }
                let geometry = &cached.meshes[placed.mesh][index];
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("Imported model"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: target.color,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Load,
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                        view: target.depth.view(),
                        depth_ops: Some(wgpu::Operations {
                            load: wgpu::LoadOp::Load,
                            store: wgpu::StoreOp::Store,
                        }),
                        stencil_ops: None,
                    }),
                    ..Default::default()
                });
                pass.set_pipeline(&pipeline);
                geometry.bind_joints(&mut pass, joints.as_ref());
                if let Some((_, group)) = &slot.binding {
                    pass.set_bind_group(0, group, &[]);
                }
                pass.set_vertex_buffer(0, geometry.vertex.slice(..));
                pass.set_vertex_buffer(1, instance_buffer.slice(..));
                pass.set_index_buffer(geometry.index.slice(..), geometry.format);
                pass.draw_indexed(0..geometry.count, 0, 0..count);
                self.stats.draws += 1;
                self.draw_stats.record_draw(std::mem::size_of::<Uniform>());
            }
        }
        Ok(())
    }
}

impl Geometry {
    fn bind_joints(&self, pass: &mut wgpu::RenderPass<'_>, joints: Option<&wgpu::BindGroup>) {
        if let (Some(joints), Some(influences)) = (joints, &self.influences) {
            pass.set_bind_group(1, joints, &[]);
            pass.set_vertex_buffer(2, influences.slice(..));
        }
    }
}

// Skip zero-scale model entities even if one of their nodes scales back up.
fn drawable_worlds(worlds: &[Mat4]) -> Result<Vec<Mat4>, ModelRenderError> {
    let mut drawable = Vec::with_capacity(worlds.len());
    for world in worlds {
        if validate::drawable(*world)? {
            drawable.push(*world);
        }
    }
    Ok(drawable)
}

/// A glow as its target can hold it. One brighter than white goes whole into
/// 16-bit light; elsewhere it would be cut channel by channel, turning orange
/// yellow, so it is brought down to white with its color kept.
pub(super) fn glow(emissive: [f32; 3], target: crate::WorldTarget) -> [f32; 3] {
    let peak = emissive.into_iter().fold(1.0_f32, f32::max);
    if target.format == crate::HDR_WORLD_FORMAT {
        emissive
    } else {
        emissive.map(|channel| channel / peak)
    }
}

fn uniform(draw: &ModelDraw<'_>, surface: &ModelSurface, target: crate::WorldTarget) -> Uniform {
    let factors = draw.material.unwrap_or(crate::MaterialFactors {
        base_color: surface.base_color,
        metallic: surface.metallic,
        roughness: surface.roughness,
        emissive: glow(surface.emissive, target),
    });
    let lighting = &draw.lighting;
    let ambient = Vec3::from_array(lighting.ambient_color) * lighting.ambient_intensity;
    let light = Vec3::from_array(lighting.directional_color) * lighting.directional_intensity;
    let direction = -Vec3::from_array(lighting.directional_direction);
    let local = draw
        .shadows
        .enabled
        .then(|| crate::shadow::spotlight_view_projection(lighting))
        .flatten();
    Uniform {
        local_shadow_projection: local
            .map_or(Mat4::IDENTITY, |(_, matrix)| matrix)
            .to_cols_array_2d(),
        local_shadow: [
            local.map_or(-1.0, |(index, _)| {
                u8::try_from(index).map_or(-1.0, f32::from)
            }),
            0.002,
            0.0,
            0.0,
        ],
        local_lights: lighting.local_uniforms(),
        occluded_color: draw.occluded_color.unwrap_or([0.0; 4]),
        view_projection: draw.camera.view_projection.to_cols_array_2d(),
        base_color: factors.base_color,
        surface: [
            factors.metallic,
            factors.roughness,
            surface.alpha_cutoff.unwrap_or(-1.0),
            f32::from(draw.sidedness.resolve(surface.double_sided)),
        ],
        ambient: ambient.extend(0.0).to_array(),
        direction: direction.extend(0.0).to_array(),
        light: light.extend(0.0).to_array(),
        eye: draw
            .camera
            .position
            .extend(draw.fog.height_falloff)
            .to_array(),
        light_view_projection: draw.light_view_projection.to_cols_array_2d(),
        shadow: [
            draw.shadows.bias,
            f32::from(draw.shadows.enabled && lighting.directional_intensity > 0.0),
            surface.normal_texture.map_or(0.0, |_| surface.normal_scale),
            f32::from(surface.metallic_roughness_texture.is_some()),
        ],
        fog_color: [
            draw.fog.color[0],
            draw.fog.color[1],
            draw.fog.color[2],
            f32::from(draw.fog.enabled),
        ],
        emissive: [
            factors.emissive[0],
            factors.emissive[1],
            factors.emissive[2],
            surface
                .occlusion_texture
                .map_or(0.0, |_| surface.occlusion_strength),
        ],
        fog_params: [
            draw.fog.start,
            draw.fog.distance,
            draw.fog.density,
            draw.fog.height,
        ],
    }
}

fn bind(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    uniform: &wgpu::Buffer,
    [color, normal, metallic_roughness, emissive, occlusion]: [&ModelTexture; 5],
    (shadow_map, local_shadow_map): (&ShadowMap, &ShadowMap),
    surroundings: &SurroundingsGpu,
) -> wgpu::BindGroup {
    let [sky, sky_sampler, surroundings] = surroundings.entries();
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("Imported model draw"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::TextureView(&color.color),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::Sampler(&color.sampler),
            },
            wgpu::BindGroupEntry {
                binding: 3,
                resource: wgpu::BindingResource::TextureView(shadow_map.view()),
            },
            wgpu::BindGroupEntry {
                binding: 4,
                resource: wgpu::BindingResource::Sampler(shadow_map.sampler()),
            },
            wgpu::BindGroupEntry {
                binding: 5,
                resource: wgpu::BindingResource::TextureView(&normal.linear),
            },
            wgpu::BindGroupEntry {
                binding: 6,
                resource: wgpu::BindingResource::Sampler(&normal.sampler),
            },
            wgpu::BindGroupEntry {
                binding: 7,
                resource: wgpu::BindingResource::TextureView(&metallic_roughness.linear),
            },
            wgpu::BindGroupEntry {
                binding: 8,
                resource: wgpu::BindingResource::Sampler(&metallic_roughness.sampler),
            },
            wgpu::BindGroupEntry {
                binding: 9,
                resource: wgpu::BindingResource::TextureView(local_shadow_map.view()),
            },
            sky,
            sky_sampler,
            surroundings,
            wgpu::BindGroupEntry {
                binding: 13,
                resource: wgpu::BindingResource::TextureView(&emissive.color),
            },
            wgpu::BindGroupEntry {
                binding: 14,
                resource: wgpu::BindingResource::Sampler(&emissive.sampler),
            },
            wgpu::BindGroupEntry {
                binding: 15,
                resource: wgpu::BindingResource::TextureView(&occlusion.linear),
            },
            wgpu::BindGroupEntry {
                binding: 16,
                resource: wgpu::BindingResource::Sampler(&occlusion.sampler),
            },
        ],
    })
}

fn upload_geometry(
    device: &wgpu::Device,
    asset: &RenderModel,
) -> Result<Vec<Vec<Geometry>>, ModelRenderError> {
    let limit = device.limits();
    let mut meshes = Vec::new();
    for (mesh_index, mesh) in asset.data().meshes.iter().enumerate() {
        let mut primitives = Vec::new();
        for (index, primitive) in mesh.iter().enumerate() {
            let influences: &[u8] = asset.rig().map_or(&[], |rig| {
                bytemuck::cast_slice(rig.influences(mesh_index, index))
            });
            let vertices = bytemuck::cast_slice(&primitive.vertices);
            let (indices, format): (&[u8], _) = match &primitive.indices {
                ModelIndexData::U16(v) => (bytemuck::cast_slice(v), wgpu::IndexFormat::Uint16),
                ModelIndexData::U32(v) => (bytemuck::cast_slice(v), wgpu::IndexFormat::Uint32),
            };
            if vertices.len() as u64 > limit.max_buffer_size
                || indices.len() as u64 > limit.max_buffer_size
                || influences.len() as u64 > limit.max_buffer_size
            {
                return Err(ModelRenderError::DeviceLimit("geometry buffer size".into()));
            }
            let count = u32::try_from(
                indices.len()
                    / if format == wgpu::IndexFormat::Uint16 {
                        2
                    } else {
                        4
                    },
            )
            .map_err(|_| ModelRenderError::DeviceLimit("index count".into()))?;
            primitives.push(Geometry {
                vertex: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("Imported vertices"),
                    contents: vertices,
                    usage: wgpu::BufferUsages::VERTEX,
                }),
                influences: (!influences.is_empty()).then(|| {
                    device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                        label: Some("Imported joint influences"),
                        contents: influences,
                        usage: wgpu::BufferUsages::VERTEX,
                    })
                }),
                index: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("Imported indices"),
                    contents: indices,
                    usage: wgpu::BufferUsages::INDEX,
                }),
                count,
                format,
            });
        }
        meshes.push(primitives);
    }
    Ok(meshes)
}
