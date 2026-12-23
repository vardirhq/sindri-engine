use super::uniform::cube_uniform;
use crate::{
    DepthTarget, FogSettings, MeshBuffers, MeshSurface, PassEncoder, PassTarget, ShadowSettings,
    WorldLighting,
};
use glam::{Mat4, Vec3};

#[allow(clippy::too_many_arguments, clippy::too_many_lines)]
pub(super) fn encode_mesh_buffers(
    queue: &wgpu::Queue,
    encoder: &mut impl PassEncoder,
    target: (&wgpu::TextureView, &DepthTarget),
    model: Mat4,
    model_view_projection: Mat4,
    lighting: &WorldLighting,
    light_view_projection: Mat4,
    shadows: ShadowSettings,
    ambient_occlusion_strength: f32,
    fog: FogSettings,
    camera_position: Vec3,
    surface: MeshSurface,
    material: Option<crate::MaterialFactors>,
    state: (&wgpu::Buffer, &wgpu::RenderPipeline, &wgpu::BindGroup),
    mesh: &MeshBuffers,
    label: &str,
    counters: &mut crate::MeshDrawStats,
) {
    let (uniform, pipeline, bind_group) = state;
    queue.write_buffer(
        uniform,
        0,
        bytemuck::bytes_of(&cube_uniform(
            model,
            model_view_projection,
            lighting,
            light_view_projection,
            shadows,
            ambient_occlusion_strength,
            fog,
            camera_position,
            surface,
            material,
        )),
    );
    let started = encoder.draw_onto(label, PassTarget::world(target.0, target.1, None), |pass| {
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, bind_group, &[]);
        mesh.draw(pass);
    });
    counters.record_draw(started, std::mem::size_of::<super::uniform::CubeUniform>());
}
