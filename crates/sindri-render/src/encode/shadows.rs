//! Which shadow maps a frame needs, and drawing the world into them.

use glam::{Mat4, Vec3};

use super::FrameEncodeError;
use crate::encode_model_batches::batches;
use crate::model::PosedModel;
use crate::pass::FramePasses;
use crate::textured_cube::CachedMeshRequest;
use crate::{
    DrawContext, FrameCommand, FramePass, RenderStage, TextureRegistry, TexturedCubeRenderer,
    aabb_in_view, light_reaches_view, placed_aabb,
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
    let bounds: Vec<_> = batches
        .iter()
        .map(|batch| caster_bounds(&batch.pass.command))
        .collect();
    for local in [false, true] {
        if !begin_map(cube, encoder, local, camera) {
            continue;
        }
        let light = cube.shadow_view();
        for (batch, bounds) in batches.iter().zip(&bounds) {
            let pass = batch.pass;
            cube.set_material(pass.material)?;
            cube.set_sidedness(pass.sidedness);
            match &pass.command {
                FrameCommand::Model { asset, pose, .. } => {
                    let model = PosedModel {
                        asset,
                        pose: pose.as_deref(),
                    };
                    let worlds: Vec<_> = batch
                        .worlds
                        .iter()
                        .copied()
                        .filter(|world| casts(*bounds, *world, light))
                        .collect();
                    if !worlds.is_empty() {
                        cube.encode_shadow_models(device, queue, encoder, model, &worlds)?;
                    }
                }
                FrameCommand::TexturedCube { model, .. } if casts(*bounds, *model, light) => {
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

/// Starts the sun's shadow map, or the `local` spotlight's. Whether there is
/// anything to draw into it.
fn begin_map(
    cube: &mut TexturedCubeRenderer,
    encoder: &mut FramePasses<'_>,
    local: bool,
    camera: Mat4,
) -> bool {
    if !local {
        if cube.shadows_enabled() {
            cube.begin_shadow_pass(encoder, camera);
        }
        return cube.shadows_enabled();
    }
    if !cube.local_shadow_enabled() {
        return false;
    }
    // Cleared even when nothing is drawn into it, so no older shadow is left.
    cube.begin_local_shadow_pass(encoder);
    let reaches = light_reaches_view(cube.shadow_view(), camera);
    if !reaches {
        cube.finish_local_shadow_pass(camera);
    }
    reaches
}

/// The box a caster fills in its own space, where it is known without reading
/// its vertices. A caster with none is drawn into every map.
fn caster_bounds(command: &FrameCommand) -> Option<(Vec3, Vec3)> {
    match command {
        FrameCommand::Model { asset, pose, .. } => match pose.as_deref() {
            Some(pose) => asset.posed_bounds(Some(pose)),
            None => asset.bounds(),
        },
        FrameCommand::TexturedCube { .. } => Some((Vec3::splat(-0.5), Vec3::splat(0.5))),
        _ => None,
    }
}

/// Whether a caster placed by `world` could reach the map drawn through
/// `light`. What lies outside it would be clipped away whole.
fn casts(bounds: Option<(Vec3, Vec3)>, world: Mat4, light: Mat4) -> bool {
    bounds
        .and_then(|(min, max)| placed_aabb(world, min, max))
        .is_none_or(|(low, high)| aabb_in_view(low, high, light))
}
