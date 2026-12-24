//! Meshes built while the game runs.
//!
//! A model file is made before the game starts. A town that grows along a
//! street the player just drew cannot be, so a script describes its shapes and
//! this turns them into the same [`RenderModel`] an imported file becomes: it
//! is culled, lit, fogged and shadowed as one. What a mesh holds is flat-shaded
//! triangles with a color at each corner, in the space of the entity it is
//! built for.
//!
//! Runtime state beside the world, like [`crate::Effects2d`]: derived by
//! scripts and never saved into a scene. A finished mesh does not change;
//! building one again replaces it.

use std::collections::HashMap;
use std::sync::Arc;

use glam::{Mat4, Vec3};
use sindri_core::{EntityId, World};
use sindri_render::{
    MaterialFactors, ModelData, ModelGeometry, ModelHierarchyNode, ModelIndexData, ModelSurface,
    ModelVertex, RenderModel,
};
use thiserror::Error;

/// How many triangles one mesh may hold. A script that reaches this is adding
/// to one mesh what belongs in several, which can be drawn and culled apart.
pub const TRIANGLE_LIMIT: usize = 100_000;

/// The most sides a turned shape may have.
const SIDE_LIMIT: u32 = 128;

/// What a built mesh is made of where its entity has no material.
pub(crate) const BUILT_SURFACE: MaterialFactors = MaterialFactors {
    base_color: [1.0; 4],
    metallic: 0.0,
    roughness: 0.9,
    emissive: [1.0; 3],
};

#[derive(Clone, Copy, Debug, Error, PartialEq, Eq)]
pub enum MeshBuildError {
    #[error("a mesh takes finite numbers")]
    NotFinite,
    #[error("a mesh holds at most {TRIANGLE_LIMIT} triangles; build several")]
    TooLarge,
    #[error("a turned shape needs 3 to {SIDE_LIMIT} sides")]
    Sides,
    #[error("a box needs an along and an up that are not zero and not the same direction")]
    Axes,
    #[error("no mesh has been begun")]
    NotBegun,
}

/// A mesh being put together, one shape at a time.
#[derive(Clone, Debug)]
pub struct MeshBuilder {
    vertices: Vec<ModelVertex>,
    /// Linear color, then how much of the glow what follows gives off.
    paint: [f32; 4],
}

impl Default for MeshBuilder {
    fn default() -> Self {
        Self {
            vertices: Vec::new(),
            paint: [1.0, 1.0, 1.0, 0.0],
        }
    }
}

impl MeshBuilder {
    #[must_use]
    pub const fn triangles(&self) -> usize {
        self.vertices.len() / 3
    }

    /// The linear color of what is added next, and its part of the mesh's
    /// glow: 0 for a surface that only catches light, 1 for a lit window.
    pub fn paint(&mut self, color: [f32; 3], glow: f32) -> Result<(), MeshBuildError> {
        let paint = [color[0], color[1], color[2], glow];
        if !paint.iter().all(|value| value.is_finite()) {
            return Err(MeshBuildError::NotFinite);
        }
        self.paint = paint.map(|value| value.max(0.0));
        Ok(())
    }

    /// A triangle seen from the side its corners run counterclockwise on.
    pub fn triangle(&mut self, corners: [impl Into<Vec3>; 3]) -> Result<(), MeshBuildError> {
        self.shaded(corners.map(Into::into), [1.0; 3])
    }

    /// Four corners in order round the edge, counterclockwise from the side
    /// they are seen on, split between the first and the third.
    pub fn quad(&mut self, corners: [impl Into<Vec3>; 4]) -> Result<(), MeshBuildError> {
        self.shaded_quad(corners, [1.0; 4])
    }

    /// A quad whose paint is multiplied by a brightness at each corner, for a
    /// wall that darkens towards the ground.
    pub fn shaded_quad(
        &mut self,
        corners: [impl Into<Vec3>; 4],
        [at_a, at_b, at_c, at_d]: [f32; 4],
    ) -> Result<(), MeshBuildError> {
        let [a, b, c, d] = corners.map(Into::into);
        self.shaded([a, b, c], [at_a, at_b, at_c])?;
        self.shaded([a, c, d], [at_a, at_c, at_d])
    }

    /// A box between two corners, each measured in the frame `placed` gives as
    /// its origin, along and up: how far along, how far up, and how far out
    /// towards whoever faces it with `along` running to their right.
    pub fn cuboid(
        &mut self,
        placed: [impl Into<Vec3>; 3],
        corners: [impl Into<Vec3>; 2],
    ) -> Result<(), MeshBuildError> {
        let [origin, along, up] = placed.map(Into::into);
        let [from, to] = corners.map(Into::into);
        if ![origin, along, up, from, to].iter().all(|v| v.is_finite()) {
            return Err(MeshBuildError::NotFinite);
        }
        let out = along.cross(up).normalize_or_zero();
        if out == Vec3::ZERO {
            return Err(MeshBuildError::Axes);
        }
        let (low, high) = (from.min(to), from.max(to));
        let at = |x: f32, y: f32, z: f32| origin + along * x + up * y + out * z;
        let [lbn, rbn, rtn, ltn] = [
            (low.x, low.y),
            (high.x, low.y),
            (high.x, high.y),
            (low.x, high.y),
        ]
        .map(|(x, y)| at(x, y, high.z));
        let [lbf, rbf, rtf, ltf] = [
            (low.x, low.y),
            (high.x, low.y),
            (high.x, high.y),
            (low.x, high.y),
        ]
        .map(|(x, y)| at(x, y, low.z));
        for face in [
            [lbn, rbn, rtn, ltn],
            [rbf, lbf, ltf, rtf],
            [rbn, rbf, rtf, rtn],
            [lbf, lbn, ltn, ltf],
            [ltn, rtn, rtf, ltf],
            [lbf, rbf, rbn, lbn],
        ] {
            self.quad(face)?;
        }
        Ok(())
    }

    /// A shape turned on an upright axis at `base`: each point of `profile`
    /// is a radius and a height, listed bottom to top for a shape seen from
    /// outside. A radius of 0 closes it to a point.
    pub fn lathe(
        &mut self,
        base: impl Into<Vec3>,
        profile: &[[f32; 2]],
        sides: u32,
    ) -> Result<(), MeshBuildError> {
        if !(3..=SIDE_LIMIT).contains(&sides) {
            return Err(MeshBuildError::Sides);
        }
        let base = base.into();
        #[allow(clippy::cast_precision_loss)]
        let ring = |[radius, height]: [f32; 2], side: u32| {
            let turn = (side % sides) as f32 / sides as f32 * std::f32::consts::TAU;
            base + Vec3::new(turn.cos() * radius, height, -turn.sin() * radius)
        };
        for pair in profile.windows(2) {
            for side in 0..sides {
                self.quad([
                    ring(pair[0], side),
                    ring(pair[0], side + 1),
                    ring(pair[1], side + 1),
                    ring(pair[1], side),
                ])?;
            }
        }
        Ok(())
    }

    fn shaded(&mut self, corners: [Vec3; 3], shades: [f32; 3]) -> Result<(), MeshBuildError> {
        let [a, b, c] = corners;
        if !corners.iter().all(|corner| corner.is_finite())
            || !shades.iter().all(|shade| shade.is_finite())
        {
            return Err(MeshBuildError::NotFinite);
        }
        // A sliver with no area is what a turned shape has at its point, and
        // draws nothing, so it is left out rather than refused.
        let normal = (b - a).cross(c - a).normalize_or_zero();
        if normal == Vec3::ZERO {
            return Ok(());
        }
        if self.triangles() >= TRIANGLE_LIMIT {
            return Err(MeshBuildError::TooLarge);
        }
        let [red, green, blue, glow] = self.paint;
        for (corner, shade) in corners.into_iter().zip(shades) {
            let shade = shade.max(0.0);
            self.vertices.push(ModelVertex {
                position: corner.to_array(),
                normal: normal.to_array(),
                uv: [0.0; 2],
                color: [red * shade, green * shade, blue * shade, glow],
            });
        }
        Ok(())
    }

    /// The finished model, or `None` when nothing was added.
    fn finish(self) -> Option<Arc<RenderModel>> {
        let count = u32::try_from(self.vertices.len()).ok()?;
        if count == 0 {
            return None;
        }
        RenderModel::new(ModelData {
            nodes: vec![ModelHierarchyNode {
                name: None,
                local_transform: Mat4::IDENTITY,
                children: Vec::new(),
                mesh: Some(0),
            }],
            roots: vec![0],
            meshes: vec![vec![ModelGeometry {
                vertices: self.vertices,
                indices: ModelIndexData::U32((0..count).collect()),
                material: Some(0),
            }]],
            surfaces: vec![ModelSurface {
                metallic: BUILT_SURFACE.metallic,
                roughness: BUILT_SURFACE.roughness,
                emissive: BUILT_SURFACE.emissive,
                ..ModelSurface::default()
            }],
            images: Vec::new(),
        })
        .ok()
        .map(Arc::new)
    }
}

#[derive(Clone, Debug)]
pub(crate) struct BuiltMesh {
    pub model: Arc<RenderModel>,
    pub glow: Option<[f32; 3]>,
}

/// Every mesh a run's scripts have built, by the entity that wears it.
#[derive(Clone, Debug, Default)]
pub struct BuiltMeshes {
    building: Option<MeshBuilder>,
    meshes: HashMap<EntityId, BuiltMesh>,
}

impl BuiltMeshes {
    /// Starts a mesh, dropping one begun and never finished.
    pub fn begin(&mut self) {
        self.building = Some(MeshBuilder::default());
    }

    /// The mesh being built.
    pub fn building(&mut self) -> Result<&mut MeshBuilder, MeshBuildError> {
        self.building.as_mut().ok_or(MeshBuildError::NotBegun)
    }

    /// Gives `entity` the mesh being built, in place of any it had, keeping
    /// its glow. Answers how many triangles it holds; one with none leaves the
    /// entity with no mesh.
    pub fn finish(&mut self, entity: EntityId) -> Result<usize, MeshBuildError> {
        let builder = self.building.take().ok_or(MeshBuildError::NotBegun)?;
        let triangles = builder.triangles();
        if let Some(model) = builder.finish() {
            let glow = self.meshes.get(&entity).and_then(|mesh| mesh.glow);
            self.meshes.insert(entity, BuiltMesh { model, glow });
        } else {
            self.meshes.remove(&entity);
        }
        Ok(triangles)
    }

    /// The linear light a mesh's glowing paint gives off. Answers whether the
    /// entity has a mesh.
    pub fn set_glow(&mut self, entity: EntityId, glow: [f32; 3]) -> Result<bool, MeshBuildError> {
        if !glow.iter().all(|value| value.is_finite()) {
            return Err(MeshBuildError::NotFinite);
        }
        let Some(mesh) = self.meshes.get_mut(&entity) else {
            return Ok(false);
        };
        mesh.glow = Some(glow.map(|value| value.max(0.0)));
        Ok(true)
    }

    /// Takes an entity's mesh away. Answers whether it had one.
    pub fn remove(&mut self, entity: EntityId) -> bool {
        self.meshes.remove(&entity).is_some()
    }

    /// Lets go of the meshes of entities that are gone.
    pub fn forget_despawned(&mut self, world: &World) {
        self.meshes.retain(|entity, _| world.contains(*entity));
    }

    /// How many entities wear a built mesh.
    #[must_use]
    pub fn len(&self) -> usize {
        self.meshes.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.meshes.is_empty()
    }

    /// Every mesh in entity order, so a frame draws the same way each time.
    pub(crate) fn iter(&self) -> impl Iterator<Item = (EntityId, &BuiltMesh)> {
        let mut meshes: Vec<_> = self.meshes.iter().map(|(id, mesh)| (*id, mesh)).collect();
        meshes.sort_unstable_by_key(|(entity, _)| *entity);
        meshes.into_iter()
    }
}

#[cfg(test)]
#[path = "built_mesh_tests.rs"]
mod tests;
