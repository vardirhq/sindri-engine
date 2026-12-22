//! Picking that also sees imported models, which only an extractor holds.

use glam::{Mat4, Vec3};
use sindri_core::{EntityId, World};

use super::{
    Hit, RaySegment, nearer_hit, nearest_mesh, pick_in_front_of, transform_matrix, transform_of,
};
use crate::{ModelAnimations, ModelComponent, SceneExtractError, SceneExtractor};

impl SceneExtractor {
    /// [`super::pick_world`], and the imported models too, each met by the
    /// triangles it draws in the pose `animations` has it in.
    pub fn pick_world(
        &self,
        world: &World,
        animations: Option<&ModelAnimations>,
        view_projection: Mat4,
        point: [f32; 2],
    ) -> Result<Option<EntityId>, SceneExtractError> {
        let Some(ray) = RaySegment::through_viewport(view_projection, point) else {
            return Ok(None);
        };
        let solid = self.nearest_solid(world, animations, ray)?;
        Ok(pick_in_front_of(
            world,
            self.components(),
            ray,
            solid,
            |_, _, local| local[0].abs() <= 0.5 && local[1].abs() <= 0.5,
        )?)
    }

    /// The place in the world under a viewport point where something solid is
    /// first met: a cube, a surface or an imported model. `None` where there
    /// is none of them. Voxel worlds and tile volumes are not asked.
    pub fn surface_under(
        &self,
        world: &World,
        animations: Option<&ModelAnimations>,
        view_projection: Mat4,
        point: [f32; 2],
    ) -> Result<Option<Vec3>, SceneExtractError> {
        let Some(ray) = RaySegment::through_viewport(view_projection, point) else {
            return Ok(None);
        };
        let solid = self.nearest_solid(world, animations, ray)?;
        Ok(solid.map(|hit| ray.near + (ray.far - ray.near) * hit.depth))
    }

    fn nearest_solid(
        &self,
        world: &World,
        animations: Option<&ModelAnimations>,
        ray: RaySegment,
    ) -> Result<Option<Hit>, SceneExtractError> {
        let mut nearest = nearest_mesh(world, self.components(), ray)?;
        for (entity, component) in self.components().query::<ModelComponent>(world)? {
            // One still loading draws nothing to click.
            let Some(model) = self.model(&component.asset) else {
                continue;
            };
            let place = transform_matrix(transform_of(world, entity));
            let Some(local) = ray.in_model_space(place) else {
                continue;
            };
            let pose = self.model_pose(world, entity, model, animations)?;
            let hit = model
                .raycast(local.near, local.far, pose.as_ref())
                .map(|depth| Hit {
                    entity,
                    depth,
                    layer: component.layer,
                });
            nearest = nearest.into_iter().chain(hit).min_by(nearer_hit);
        }
        Ok(nearest)
    }
}

#[cfg(test)]
mod tests;
