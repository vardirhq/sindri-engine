//! Draws what scripts have built, on the path every other model takes.

use sindri_core::World;
use sindri_render::ExtractedFrame;

use super::{SceneExtractError, SceneExtractor, camera::ResolvedCameras, model::DrawnModel};
use crate::BuiltMeshes;

impl SceneExtractor {
    pub(super) fn push_built_meshes(
        &self,
        world: &World,
        cameras: &ResolvedCameras,
        culling: Option<&super::frustum::Culling>,
        meshes: Option<&BuiltMeshes>,
        frame: &mut ExtractedFrame,
    ) -> Result<(), SceneExtractError> {
        let Some(meshes) = meshes else {
            return Ok(());
        };
        for (entity, mesh) in meshes.iter() {
            // An entity despawned since is drawn no more, and one switched
            // off is not drawn until it is on again, as any drawable is.
            if !world.is_active(entity) {
                continue;
            }
            self.push_model(
                world,
                DrawnModel {
                    entity,
                    named: "Mesh",
                    asset: &mesh.model,
                    pose: None,
                    layer: 0,
                    occluded_color: None,
                    glow: mesh.glow,
                },
                cameras,
                culling,
                frame,
            )?;
        }
        Ok(())
    }
}
