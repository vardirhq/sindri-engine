use glam::Mat4;

use super::{ModelRenderError, validate};

#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
#[repr(C)]
pub(super) struct ModelInstance {
    world: [[f32; 4]; 4],
    normal: [[f32; 4]; 4],
}

impl ModelInstance {
    pub(super) fn collect(models: &[Mat4], node: Mat4) -> Result<Vec<Self>, ModelRenderError> {
        let mut instances = Vec::with_capacity(models.len());
        for model in models {
            let world = *model * node;
            if validate::drawable(world)? {
                let mut normal = world.inverse().transpose().to_cols_array_2d();
                // Shading uses only the upper 3x3 of the normal transform.
                normal[3][3] = world.determinant().signum();
                instances.push(Self {
                    world: world.to_cols_array_2d(),
                    normal,
                });
            }
        }
        Ok(instances)
    }

    /// Whether this stands as in a mirror, its triangles wound the other way.
    pub(super) fn mirrored(&self) -> bool {
        self.normal[3][3] < 0.0
    }

    pub(super) const fn layout() -> wgpu::VertexBufferLayout<'static> {
        const ATTRIBUTES: [wgpu::VertexAttribute; 8] = wgpu::vertex_attr_array![
            3 => Float32x4, 4 => Float32x4, 5 => Float32x4, 6 => Float32x4,
            7 => Float32x4, 8 => Float32x4, 9 => Float32x4, 10 => Float32x4
        ];
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<Self>() as u64,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &ATTRIBUTES,
        }
    }
}

/// One transform slice per model node, shared by all of that node's primitives.
#[derive(Debug, Default)]
pub(super) struct InstanceBuffers {
    slots: Vec<Option<wgpu::Buffer>>,
    next: usize,
}

impl InstanceBuffers {
    pub(super) fn begin_submission(&mut self) {
        self.next = 0;
    }

    pub(super) fn write(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        instances: &[ModelInstance],
    ) -> Result<(wgpu::Buffer, u32), ModelRenderError> {
        let limit = device.limits().max_buffer_size;
        let size = std::mem::size_of_val(instances) as u64;
        if size > limit {
            return Err(ModelRenderError::DeviceLimit(
                "model instance buffer size".into(),
            ));
        }
        let count = u32::try_from(instances.len())
            .map_err(|_| ModelRenderError::DeviceLimit("model instance count".into()))?;
        if self.next == self.slots.len() {
            self.slots.push(None);
        }
        let slot = &mut self.slots[self.next];
        self.next += 1;
        if slot.as_ref().is_none_or(|buffer| buffer.size() < size) {
            *slot = Some(device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Imported model instance transforms"),
                size: size.checked_next_power_of_two().unwrap_or(limit).min(limit),
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }));
        }
        let buffer = slot.as_ref().expect("the instance buffer was allocated");
        queue.write_buffer(buffer, 0, bytemuck::cast_slice(instances));
        Ok((buffer.clone(), count))
    }
}
