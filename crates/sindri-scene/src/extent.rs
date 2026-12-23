//! How much of the world a set of entities takes up, for a view to frame.

use glam::{Mat4, Quat, Vec3};
use sindri_core::{EntityId, SceneComponent, World};

use crate::components::{TextComponent, TileVolumeComponent, VoxelWorldComponent};
use crate::{
    MeshComponent, MeshPrimitive, ModelAnimations, ModelComponent, SceneExtractError,
    SceneExtractor, SpriteComponent, TilemapComponent,
};

/// The box around some entities.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WorldExtent {
    pub low: Vec3,
    pub high: Vec3,
    /// Whether the box holds everything they draw. A tilemap, a tile volume, a
    /// voxel world and text are counted only by where they stand, so with one
    /// of those there the box may be too small.
    pub whole: bool,
}

impl WorldExtent {
    #[must_use]
    pub fn centre(&self) -> Vec3 {
        (self.low + self.high) / 2.0
    }

    /// The radius of the ball around the box: nothing for a lone point.
    #[must_use]
    pub fn radius(&self) -> f32 {
        self.low.distance(self.high) / 2.0
    }

    fn take(&mut self, point: Vec3) {
        if point.is_finite() {
            self.low = self.low.min(point);
            self.high = self.high.max(point);
        }
    }

    /// Takes in all eight corners of a box standing at `place`.
    fn take_box(&mut self, place: Mat4, low: Vec3, high: Vec3) {
        for corner in 0..8 {
            let side = |bit: i32| corner & bit != 0;
            self.take(place.transform_point3(Vec3::select(
                glam::BVec3::new(side(1), side(2), side(4)),
                high,
                low,
            )));
        }
    }
}

impl SceneExtractor {
    /// The box around every entity `chosen` says yes to, by what each draws
    /// and where it stands. `None` when there are none.
    ///
    /// A model that is still loading is counted by where it stands too.
    pub fn extent_of(
        &self,
        world: &World,
        animations: Option<&ModelAnimations>,
        chosen: impl Fn(EntityId) -> bool,
    ) -> Result<Option<WorldExtent>, SceneExtractError> {
        self.measure(world, animations, Mat4::IDENTITY, true, chosen)
    }

    /// The box around what `entity` and everything under it draws, in the
    /// entity's own space: before its position, rotation and scale. `None`
    /// when they draw nothing that can be measured, as while a model loads.
    pub fn drawn_around(
        &self,
        world: &World,
        animations: Option<&ModelAnimations>,
        entity: EntityId,
    ) -> Result<Option<WorldExtent>, SceneExtractError> {
        let own = place(world, entity).inverse();
        self.measure(world, animations, own, false, |other| {
            let mut at = Some(other);
            while let Some(candidate) = at.filter(|candidate| *candidate != entity) {
                at = world.get(candidate).and_then(|data| data.parent);
            }
            at.is_some()
        })
    }

    /// The box around what is `chosen`, seen from the space `into` leads to.
    fn measure(
        &self,
        world: &World,
        animations: Option<&ModelAnimations>,
        into: Mat4,
        bare_points: bool,
        chosen: impl Fn(EntityId) -> bool,
    ) -> Result<Option<WorldExtent>, SceneExtractError> {
        const UNMEASURED: [&str; 4] = [
            TilemapComponent::TYPE_NAME,
            TileVolumeComponent::TYPE_NAME,
            VoxelWorldComponent::TYPE_NAME,
            TextComponent::TYPE_NAME,
        ];
        let mut extent = WorldExtent {
            low: Vec3::INFINITY,
            high: Vec3::NEG_INFINITY,
            whole: true,
        };
        let place = |entity| into * place(world, entity);
        let mut drawn = std::collections::BTreeSet::new();

        for (entity, mesh) in self.components().query::<MeshComponent>(world)? {
            if !chosen(entity) {
                continue;
            }
            let at = place(entity);
            drawn.insert(entity);
            match (mesh.primitive, &mesh.surface) {
                (MeshPrimitive::Surface, Some(surface)) => {
                    for vertex in &surface.vertices {
                        extent.take(at.transform_point3(Vec3::from_array(*vertex)));
                    }
                }
                _ => extent.take_box(at, Vec3::splat(-0.5), Vec3::splat(0.5)),
            }
        }
        for (entity, component) in self.components().query::<ModelComponent>(world)? {
            let Some(model) = self.model(&component.asset).filter(|_| chosen(entity)) else {
                continue;
            };
            let pose = self.model_pose(world, entity, model, animations)?;
            if let Some((low, high)) = model.posed_bounds(pose.as_ref()) {
                drawn.insert(entity);
                extent.take_box(place(entity), low, high);
            }
        }
        for (entity, sprite) in self.components().query::<SpriteComponent>(world)? {
            if chosen(entity) {
                drawn.insert(entity);
                let [left, bottom, right, top] = sprite.object_bounds([-0.5, -0.5, 0.5, 0.5]);
                let corners = (Vec3::new(left, bottom, 0.0), Vec3::new(right, top, 0.0));
                extent.take_box(place(entity), corners.0, corners.1);
            }
        }
        // Whatever draws nothing that can be measured is still somewhere. What
        // was measured is not counted again by its origin, which can lie well
        // outside a mesh.
        for (entity, data) in world.entities().filter(|(entity, _)| chosen(*entity)) {
            extent.whole &= !UNMEASURED
                .iter()
                .any(|kind| data.components.contains_key(*kind));
            if bare_points
                && !drawn.contains(&entity)
                && let Some(at) = world.world_transform(entity)
            {
                extent.take(into.transform_point3(Vec3::from_array(at.position)));
            }
        }
        Ok((extent.low.cmple(extent.high).all()).then_some(extent))
    }
}

fn place(world: &World, entity: EntityId) -> Mat4 {
    let at = world.world_transform(entity).unwrap_or_default();
    Mat4::from_scale_rotation_translation(
        Vec3::from_array(at.scale),
        Quat::from_array(at.rotation),
        Vec3::from_array(at.position),
    )
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use sindri_core::{EntityData, Transform3D};

    use super::*;

    fn spawn(world: &mut World, x: f32, kind: &str, payload: serde_json::Value) -> EntityId {
        world.spawn(EntityData {
            transform_3d: Some(Transform3D {
                position: [x, 0.0, 0.0],
                scale: [2.0, 1.0, 1.0],
                ..Transform3D::default()
            }),
            components: [(kind.to_owned(), payload)].into(),
            ..EntityData::default()
        })
    }

    #[test]
    fn a_box_holds_what_is_drawn_and_says_when_it_cannot() {
        let scene = SceneExtractor::new().unwrap();
        let mut world = World::default();
        let extent = |world: &World, only: Option<EntityId>| {
            scene
                .extent_of(world, None, |entity| only.is_none_or(|it| it == entity))
                .unwrap()
        };
        assert_eq!(extent(&world, None), None);

        let texture = "procedural:checkerboard";
        let cube = json!({ "primitive": "cube", "texture": texture });
        let cube = spawn(&mut world, 10.0, "sindri.mesh", cube);
        let around = extent(&world, Some(cube)).unwrap();
        assert_eq!(around.low, Vec3::new(9.0, -0.5, -0.5));
        assert_eq!(around.high, Vec3::new(11.0, 0.5, 0.5));
        assert!(around.whole);

        let sprite = json!({ "texture": texture, "space": "world", "offset": [1.0, 0.0] });
        spawn(&mut world, -4.0, "sindri.sprite", sprite);
        let both = extent(&world, None).unwrap();
        assert_eq!(both.low, Vec3::new(-3.0, -0.5, -0.5), "not its origin");
        assert_eq!(both.high, Vec3::new(11.0, 0.5, 0.5));

        let loading = json!({ "asset": "missing.glb" });
        let loading = spawn(&mut world, 3.0, "sindri.model", loading);
        let point = extent(&world, Some(loading)).unwrap();
        assert_eq!((point.low, point.high), (Vec3::X * 3.0, Vec3::X * 3.0));

        let text = spawn(&mut world, 0.0, TextComponent::TYPE_NAME, json!({}));
        assert!(!extent(&world, Some(text)).unwrap().whole);

        let own = |entity| scene.drawn_around(&world, None, entity).unwrap();
        let around = own(cube).unwrap();
        assert!(around.low.abs_diff_eq(Vec3::splat(-0.5), 1e-5), "unscaled");
        assert!(around.high.abs_diff_eq(Vec3::splat(0.5), 1e-5));
        assert_eq!(own(loading), None, "a bare point is nothing to measure");
    }

    #[test]
    fn a_parent_is_measured_by_its_children() {
        let scene = SceneExtractor::new().unwrap();
        let mut world = World::default();
        let body = spawn(&mut world, 5.0, "note", json!({}));
        let cube = json!({ "primitive": "cube", "texture": "procedural:checkerboard" });
        let cube = spawn(&mut world, 3.0, "sindri.mesh", cube.clone());
        world.get_mut(cube).unwrap().parent = Some(body);
        let around = scene.drawn_around(&world, None, body).unwrap().unwrap();
        assert!(around.low.abs_diff_eq(Vec3::new(2.0, -0.5, -0.5), 1e-5));
        assert!(around.high.abs_diff_eq(Vec3::new(4.0, 0.5, 0.5), 1e-5));
    }
}
