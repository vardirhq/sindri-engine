//! Where a line meets a model, for clicking on one.

use glam::{Mat4, Vec3};

use super::{ModelGeometry, ModelIndexData, ModelInfluence, ModelPose, RenderModel};

impl RenderModel {
    /// How far along the line `from` to `to`, 0 to 1, it first meets a
    /// triangle the model draws in `pose`, all in the model's space.
    ///
    /// A single-sided triangle is met only from the front, as it is drawn: a
    /// room seen from outside through its missing wall is reached, too. A
    /// texture's cut-out holes count as solid.
    #[must_use]
    pub fn raycast(&self, from: Vec3, to: Vec3, pose: Option<&ModelPose>) -> Option<f32> {
        let (low, high) = self.posed_bounds(pose)?;
        if !crosses_box(from, to, low, high) {
            return None;
        }
        let mut nearest: Option<f32> = None;
        for placed in self.placed(pose) {
            // A mirrored node turns its triangles inside out; they are drawn
            // facing the way they were made to.
            let mirrored = placed.transform.determinant() < 0.0;
            for (index, primitive) in self.data.meshes[placed.mesh].iter().enumerate() {
                let skin = placed.joints.as_deref().zip(
                    self.rig
                        .as_ref()
                        .map(|rig| rig.influences(placed.mesh, index)),
                );
                let double_sided = primitive
                    .material
                    .is_some_and(|material| self.data.surfaces[material].double_sided);
                let at = |vertex| match skin {
                    Some((joints, influences)) => skinned(primitive, vertex, joints, influences),
                    None => placed
                        .transform
                        .transform_point3(position(primitive, vertex)),
                };
                for corners in triangles(&primitive.indices) {
                    let Some(crossing) = segment_triangle(from, to, corners.map(at)) else {
                        continue;
                    };
                    if (double_sided || crossing.front != mirrored)
                        && nearest.is_none_or(|nearest| crossing.along < nearest)
                    {
                        nearest = Some(crossing.along);
                    }
                }
            }
        }
        nearest
    }
}

/// A line meeting a triangle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TriangleCrossing {
    /// How far along the line, 0 to 1.
    pub along: f32,
    /// Whether it meets the side whose corners run counter-clockwise.
    pub front: bool,
}

/// Where the line `from` to `to` meets a triangle, from either side.
#[must_use]
pub fn segment_triangle(from: Vec3, to: Vec3, corners: [Vec3; 3]) -> Option<TriangleCrossing> {
    let direction = to - from;
    let one = corners[1] - corners[0];
    let other = corners[2] - corners[0];
    let normal = one.cross(other);
    let facing = -direction.dot(normal);
    if facing == 0.0 || !facing.is_finite() {
        return None;
    }
    let start = from - corners[0];
    let along = start.dot(normal) / facing;
    let turn = start.cross(direction);
    // How far across the triangle, along each of its two sides.
    let across = other.dot(turn) / facing;
    let up = -one.dot(turn) / facing;
    let inside = across >= 0.0 && up >= 0.0 && across + up <= 1.0;
    ((0.0..=1.0).contains(&along) && inside).then_some(TriangleCrossing {
        along,
        front: facing > 0.0,
    })
}

fn position(primitive: &ModelGeometry, vertex: usize) -> Vec3 {
    Vec3::from_array(primitive.vertices[vertex].position)
}

fn skinned(
    primitive: &ModelGeometry,
    vertex: usize,
    joints: &[Mat4],
    influences: &[ModelInfluence],
) -> Vec3 {
    let rest = position(primitive, vertex);
    let influence = &influences[vertex];
    influence
        .joints
        .iter()
        .zip(influence.weights)
        .filter(|(_, weight)| *weight > 0.0)
        .map(|(&joint, weight)| joints[usize::from(joint)].transform_point3(rest) * weight)
        .sum()
}

fn triangles(indices: &ModelIndexData) -> Box<dyn Iterator<Item = [usize; 3]> + '_> {
    match indices {
        ModelIndexData::U16(indices) => Box::new(
            indices
                .chunks_exact(3)
                .map(|corners| [0, 1, 2].map(|at| usize::from(corners[at]))),
        ),
        ModelIndexData::U32(indices) => Box::new(
            indices
                .chunks_exact(3)
                .map(|corners| [0, 1, 2].map(|at| corners[at] as usize)),
        ),
    }
}

fn crosses_box(from: Vec3, to: Vec3, low: Vec3, high: Vec3) -> bool {
    let direction = to - from;
    let (mut entering, mut leaving) = (0.0_f32, 1.0_f32);
    for axis in 0..3 {
        if direction[axis] == 0.0 {
            if from[axis] < low[axis] || from[axis] > high[axis] {
                return false;
            }
            continue;
        }
        let first = (low[axis] - from[axis]) / direction[axis];
        let second = (high[axis] - from[axis]) / direction[axis];
        entering = entering.max(first.min(second));
        leaving = leaving.min(first.max(second));
    }
    entering <= leaving
}

#[cfg(test)]
mod tests {
    use glam::Quat;

    use super::super::{
        ModelData, ModelHierarchyNode, ModelRigParts, ModelSkin, ModelSurface, ModelVertex,
        NodePlacement,
    };
    use super::*;

    /// A square facing +Z from `low` to `high`, on a node placed by `node`.
    fn square(node: Mat4, double_sided: bool) -> ModelData {
        let vertex = |x, y| ModelVertex {
            position: [x, y, 0.0],
            normal: [0.0, 0.0, 1.0],
            uv: [0.0; 2],
            color: ModelVertex::PLAIN,
        };
        ModelData {
            nodes: vec![ModelHierarchyNode {
                name: None,
                local_transform: node,
                children: vec![],
                mesh: Some(0),
            }],
            roots: vec![0],
            meshes: vec![vec![ModelGeometry {
                vertices: vec![
                    vertex(-1.0, -1.0),
                    vertex(1.0, -1.0),
                    vertex(1.0, 1.0),
                    vertex(-1.0, 1.0),
                ],
                indices: ModelIndexData::U16(vec![0, 1, 2, 0, 2, 3]),
                material: Some(0),
            }]],
            surfaces: vec![ModelSurface {
                double_sided,
                ..ModelSurface::default()
            }],
            ..ModelData::default()
        }
    }

    fn along_z(model: &RenderModel, x: f32, from: f32, to: f32) -> Option<f32> {
        model.raycast(Vec3::new(x, 0.25, from), Vec3::new(x, 0.25, to), None)
    }

    #[test]
    fn a_line_meets_what_is_drawn_and_only_from_the_side_it_is_drawn() {
        let model = RenderModel::new(square(Mat4::from_translation(Vec3::X * 5.0), false)).unwrap();
        assert_eq!(along_z(&model, 5.5, 4.0, -4.0), Some(0.5));
        assert_eq!(along_z(&model, 5.5, 4.0, 1.0), None, "it stops short");
        assert_eq!(along_z(&model, 0.0, 4.0, -4.0), None, "beside it");
        assert_eq!(along_z(&model, 5.5, -4.0, 4.0), None, "from behind");
        let both = RenderModel::new(square(Mat4::IDENTITY, true)).unwrap();
        assert_eq!(along_z(&both, 0.5, -4.0, 4.0), Some(0.5));
        let mirrored = Mat4::from_scale(Vec3::new(-1.0, 1.0, 1.0));
        let mirrored = RenderModel::new(square(mirrored, false)).unwrap();
        assert_eq!(along_z(&mirrored, 0.5, 4.0, -4.0), Some(0.5));
        assert_eq!(along_z(&mirrored, 0.5, -4.0, 4.0), None);
    }

    #[test]
    fn a_skinned_mesh_is_met_where_its_joints_put_it() {
        let mut data = square(Mat4::IDENTITY, false);
        let rest = NodePlacement {
            translation: Vec3::X * 3.0,
            rotation: Quat::IDENTITY,
            scale: Vec3::ONE,
        };
        data.nodes.push(ModelHierarchyNode {
            name: None,
            local_transform: rest.matrix(),
            children: vec![],
            mesh: None,
        });
        data.roots.push(1);
        let model = RenderModel::rigged(
            data,
            ModelRigParts {
                rest: vec![None, Some(rest)],
                skins: vec![ModelSkin {
                    joints: vec![1],
                    inverse_bind: vec![Mat4::IDENTITY],
                }],
                node_skins: vec![Some(0), None],
                influences: vec![vec![vec![
                    ModelInfluence {
                        joints: [0; 4],
                        weights: [1.0, 0.0, 0.0, 0.0],
                    };
                    4
                ]]],
                clips: vec![],
            },
        )
        .unwrap();
        assert_eq!(along_z(&model, 3.5, 4.0, -4.0), Some(0.5));
        assert_eq!(along_z(&model, 0.5, 4.0, -4.0), None);
    }
}
