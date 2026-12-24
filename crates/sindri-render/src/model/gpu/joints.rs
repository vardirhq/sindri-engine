//! Joint matrices for the skinned meshes of one submission.

use std::borrow::Cow;

use glam::Mat4;

use crate::{ModelRenderError, downlevel, model::rig::ModelInfluence};

/// The joints a uniform buffer holds, where there are no storage buffers: the
/// 16 KiB every device allows one.
const UNIFORM_JOINTS: usize = 256;

/// The skinning shader, reading joints from the kind of buffer `device` has.
pub(in crate::model) fn skin_shader(device: &wgpu::Device) -> Cow<'static, str> {
    const STORAGE: &str = "var<storage, read> joint_matrices: array<mat4x4<f32>>";
    const SHADER: &str = include_str!("../skin.wgsl");
    if downlevel::has_storage_buffers(device) {
        return Cow::Borrowed(SHADER);
    }
    debug_assert!(SHADER.contains(STORAGE));
    Cow::Owned(SHADER.replace(
        STORAGE,
        &format!("var<uniform> joint_matrices: array<mat4x4<f32>, {UNIFORM_JOINTS}>"),
    ))
}

/// A buffer for each skinned draw, kept between submissions. Writes happen
/// before anything is drawn, so no two draws may share one.
#[derive(Debug)]
pub(super) struct JointBuffers {
    layout: wgpu::BindGroupLayout,
    slots: Vec<(wgpu::Buffer, wgpu::BindGroup)>,
    next: usize,
    storage: bool,
}

impl JointBuffers {
    pub(super) fn new(device: &wgpu::Device) -> Self {
        let storage = downlevel::has_storage_buffers(device);
        Self {
            layout: device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("Imported model joints layout"),
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Buffer {
                        ty: if storage {
                            wgpu::BufferBindingType::Storage { read_only: true }
                        } else {
                            wgpu::BufferBindingType::Uniform
                        },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                }],
            }),
            slots: Vec::new(),
            next: 0,
            storage,
        }
    }

    pub(super) const fn layout(&self) -> &wgpu::BindGroupLayout {
        &self.layout
    }

    pub(super) fn begin_submission(&mut self) {
        self.next = 0;
    }

    pub(super) fn write(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        joints: &[Mat4],
    ) -> Result<wgpu::BindGroup, ModelRenderError> {
        let bytes: &[u8] = bytemuck::cast_slice(joints);
        let needed = bytes.len() as u64;
        // A uniform's array has one length, so its buffer always holds it all.
        let (size, most, usage) = if self.storage {
            let most = device.limits().max_storage_buffer_binding_size;
            (needed, most, wgpu::BufferUsages::STORAGE)
        } else {
            let most = (UNIFORM_JOINTS * size_of::<Mat4>()) as u64;
            (most, most, wgpu::BufferUsages::UNIFORM)
        };
        if needed > most {
            return Err(ModelRenderError::DeviceLimit("model joint count".into()));
        }
        if self
            .slots
            .get(self.next)
            .is_none_or(|(buffer, _)| buffer.size() < size)
        {
            let buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Imported model joints"),
                size,
                usage: usage | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("Imported model joints"),
                layout: &self.layout,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: buffer.as_entire_binding(),
                }],
            });
            self.slots.truncate(self.next);
            self.slots.push((buffer, group));
        }
        let (buffer, group) = &self.slots[self.next];
        self.next += 1;
        queue.write_buffer(buffer, 0, bytes);
        Ok(group.clone())
    }
}

pub(super) const INFLUENCE_ATTRIBUTES: [wgpu::VertexAttribute; 2] =
    wgpu::vertex_attr_array![11 => Uint16x4, 12 => Float32x4];

pub(in crate::model) const fn influence_layout() -> wgpu::VertexBufferLayout<'static> {
    wgpu::VertexBufferLayout {
        array_stride: std::mem::size_of::<ModelInfluence>() as u64,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &INFLUENCE_ATTRIBUTES,
    }
}
