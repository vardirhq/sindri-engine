//! Which shadow maps a frame needs, and drawing the world into them.

use super::FrameEncodeError;
use crate::encode_model_batches::batches;
use crate::model::PosedModel;
use crate::pass::FramePasses;
use crate::textured_cube::CachedMeshRequest;
use crate::{
    DrawContext, FrameCommand, FramePass, RenderStage, TextureRegistry, TexturedCubeRenderer,
};

pub(super) fn encode_directional_shadows(
    cube: &mut TexturedCubeRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    encoder: &mut wgpu::CommandEncoder,
    textures: &TextureRegistry,
    passes: &[FramePass],
) -> Result<(), FrameEncodeError> {
    if !cube.shadows_enabled() && !cube.local_shadow_enabled() {
        return Ok(());
    }
    let Some(camera) = passes
        .iter()
        .find(|pass| matches!(pass.stage, RenderStage::Opaque3d | RenderStage::Visible3d))
        .map(|pass| pass.camera.view_projection)
    else {
        return Ok(());
    };
    cube.begin_submission();
    let encoder = &mut FramePasses::new(encoder);
    let batches = batches(
        passes
            .iter()
            .filter(|pass| matches!(pass.stage, RenderStage::Opaque3d | RenderStage::Visible3d)),
    );
    for local in [false, true] {
        if local {
            if !cube.local_shadow_enabled() {
                continue;
            }
            cube.begin_local_shadow_pass(encoder);
        } else {
            if !cube.shadows_enabled() {
                continue;
            }
            cube.begin_shadow_pass(encoder, camera);
        }
        for batch in &batches {
            let pass = batch.pass;
            cube.set_material(pass.material)?;
            cube.set_sidedness(pass.sidedness);
            match &pass.command {
                FrameCommand::Model { asset, pose, .. } => {
                    let model = PosedModel {
                        asset,
                        pose: pose.as_deref(),
                    };
                    cube.encode_shadow_models(device, queue, encoder, model, &batch.worlds)?;
                }
                FrameCommand::TexturedCube { model, .. } => {
                    cube.encode_shadow_cube(device, queue, encoder, *model);
                }
                FrameCommand::RetainedTexturedMesh {
                    model, geometry, ..
                } => {
                    cube.encode_shadow_retained_mesh(device, queue, encoder, *model, geometry);
                }
                FrameCommand::TexturedMesh {
                    model,
                    vertices,
                    indices,
                    ..
                } => {
                    cube.encode_shadow_mesh(device, queue, encoder, *model, vertices, indices);
                }
                FrameCommand::CachedTexturedMesh {
                    model,
                    texture,
                    cache,
                    revision,
                    replacement,
                    surface,
                } => cube.encode_shadow_cached_mesh(
                    DrawContext {
                        device,
                        queue,
                        textures,
                        texture: *texture,
                    },
                    encoder,
                    *model,
                    CachedMeshRequest {
                        id: *cache,
                        revision: *revision,
                        replacement: replacement.as_ref(),
                        surface: *surface,
                    },
                ),
                _ => {}
            }
        }
        if local {
            cube.finish_local_shadow_pass(camera);
        }
    }
    Ok(())
}
