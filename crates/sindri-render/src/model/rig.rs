//! How a model moves: its nodes posed by a clip, and its skins' joints placed
//! by the pose.

use glam::{Mat4, Quat, Vec3};

use super::{ModelData, ModelRenderError, validate::invalid};

/// Where a node is, in parts, so two placements can be mixed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NodePlacement {
    pub translation: Vec3,
    pub rotation: Quat,
    pub scale: Vec3,
}

impl NodePlacement {
    #[must_use]
    pub fn matrix(self) -> Mat4 {
        Mat4::from_scale_rotation_translation(self.scale, self.rotation, self.translation)
    }

    /// `amount` of the way to `other`, turning the short way round.
    #[must_use]
    pub fn mix(self, other: Self, amount: f32) -> Self {
        Self {
            translation: self.translation.lerp(other.translation, amount),
            rotation: self.rotation.slerp(other.rotation, amount),
            scale: self.scale.lerp(other.scale, amount),
        }
    }
}

/// One part of a node's placement, a value for each key time.
#[derive(Clone, Debug, PartialEq)]
pub enum ClipKeys {
    Translation(Vec<Vec3>),
    Rotation(Vec<Quat>),
    Scale(Vec<Vec3>),
}

impl ClipKeys {
    const fn len(&self) -> usize {
        match self {
            Self::Translation(values) | Self::Scale(values) => values.len(),
            Self::Rotation(values) => values.len(),
        }
    }

    fn usable(&self) -> bool {
        match self {
            Self::Translation(values) | Self::Scale(values) => {
                values.iter().all(|value| value.is_finite())
            }
            Self::Rotation(values) => values.iter().all(|turn| turn.is_normalized()),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ClipChannel {
    pub node: usize,
    /// Increasing, in seconds.
    pub times: Vec<f32>,
    pub keys: ClipKeys,
    /// Hold each key until the next, instead of moving between them.
    pub step: bool,
}

impl ClipChannel {
    /// The keys on either side of `time`, and how far it is between them.
    /// Before the first and after the last, the nearest key holds.
    fn around(&self, time: f32) -> (usize, usize, f32) {
        let next = self.times.partition_point(|key| *key <= time);
        if next == 0 {
            return (0, 0, 0.0);
        }
        if next == self.times.len() || self.step {
            return (next - 1, next - 1, 0.0);
        }
        let (from, to) = (self.times[next - 1], self.times[next]);
        (next - 1, next, (time - from) / (to - from))
    }

    fn apply(&self, time: f32, placement: &mut NodePlacement) {
        let (from, to, amount) = self.around(time);
        match &self.keys {
            ClipKeys::Translation(at) => placement.translation = at[from].lerp(at[to], amount),
            ClipKeys::Rotation(turn) => placement.rotation = turn[from].slerp(turn[to], amount),
            ClipKeys::Scale(by) => placement.scale = by[from].lerp(by[to], amount),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ModelClip {
    pub name: Option<String>,
    /// In seconds.
    pub duration: f32,
    pub channels: Vec<ClipChannel>,
}

/// The four joints that move a vertex, as places in a skin's list, and their
/// shares, which add to one.
#[derive(Clone, Copy, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
#[repr(C)]
pub struct ModelInfluence {
    pub joints: [u16; 4],
    pub weights: [f32; 4],
}

#[derive(Clone, Debug, PartialEq)]
pub struct ModelSkin {
    /// Node indices.
    pub joints: Vec<usize>,
    /// For each joint, the matrix from the mesh's space into its own.
    pub inverse_bind: Vec<Mat4>,
}

/// Where every node is, relative to its parent. A node placed by a matrix has
/// no parts to move, and stays where it is.
#[derive(Clone, Debug, PartialEq)]
pub struct ModelPose(Vec<Option<NodePlacement>>);

impl ModelPose {
    #[must_use]
    pub fn node(&self, node: usize) -> Option<NodePlacement> {
        self.0.get(node).copied().flatten()
    }

    /// Moves this pose `amount` of the way to `other`, one of the same model.
    pub fn mix(&mut self, other: &Self, amount: f32) {
        for (placement, other) in self.0.iter_mut().zip(&other.0) {
            if let (Some(placement), Some(other)) = (placement, other) {
                *placement = placement.mix(*other, amount);
            }
        }
    }
}

/// What a rig is made from, before it is checked against its model.
#[derive(Clone, Debug, Default)]
pub struct ModelRigParts {
    /// For each node, its placement, or `None` if a matrix placed it.
    pub rest: Vec<Option<NodePlacement>>,
    /// For each node, the skin that moves its mesh.
    pub node_skins: Vec<Option<usize>>,
    /// For each mesh and primitive, one for each vertex. A primitive no skin
    /// moves has none.
    pub influences: Vec<Vec<Vec<ModelInfluence>>>,
    pub skins: Vec<ModelSkin>,
    pub clips: Vec<ModelClip>,
}

type Bounds = (Vec3, Vec3);

/// Everything about a model that moves, checked against its nodes.
#[derive(Clone, Debug)]
pub struct ModelRig {
    rest: ModelPose,
    node_skins: Vec<Option<usize>>,
    influences: Vec<Vec<Vec<ModelInfluence>>>,
    skins: Vec<ModelSkin>,
    clips: Vec<ModelClip>,
    /// For each mesh, a box around what each of its joints moves.
    reach: Vec<Vec<Option<Bounds>>>,
    /// Every node after its parent, with that parent.
    order: Vec<(usize, Option<usize>)>,
    /// Each node's authored matrix, for those a pose has no parts for.
    fixed: Vec<Mat4>,
}

impl ModelRig {
    pub fn new(data: &ModelData, parts: ModelRigParts) -> Result<Self, ModelRenderError> {
        let ModelRigParts {
            rest,
            node_skins,
            mut influences,
            skins,
            clips,
        } = parts;
        // Settles that children exist and that nothing is its own ancestor.
        super::validate::hierarchy(data)?;
        if rest.len() != data.nodes.len() || node_skins.len() != data.nodes.len() {
            return Err(invalid(
                "a rig needs a placement and skin entry for each node",
            ));
        }
        for skin in &skins {
            if skin.joints.is_empty()
                || skin.joints.len() != skin.inverse_bind.len()
                || skin.joints.iter().any(|&joint| joint >= rest.len())
                || !skin.inverse_bind.iter().all(Mat4::is_finite)
            {
                return Err(invalid(
                    "a skin needs known joints, each with a bind matrix",
                ));
            }
        }
        for channel in clips.iter().flat_map(|clip| &clip.channels) {
            if rest.get(channel.node).copied().flatten().is_none() {
                return Err(invalid("a clip moves a node that has no parts to move"));
            }
            if channel.times.is_empty()
                || channel.times.len() != channel.keys.len()
                || !channel.times.iter().all(|time| time.is_finite())
                || channel.times.windows(2).any(|pair| pair[0] >= pair[1])
                || !channel.keys.usable()
            {
                return Err(invalid("clip keys must be usable, at increasing times"));
            }
        }
        check_influences(data, &node_skins, &skins, &mut influences)?;
        let mut child = vec![false; data.nodes.len()];
        for node in &data.nodes {
            for &index in &node.children {
                child[index] = true;
            }
        }
        let mut order = Vec::with_capacity(data.nodes.len());
        let mut pending: Vec<_> = (0..data.nodes.len())
            .filter(|&node| !child[node])
            .map(|node| (node, None))
            .collect();
        while let Some((node, parent)) = pending.pop() {
            order.push((node, parent));
            let children = &data.nodes[node].children;
            pending.extend(children.iter().map(|&child| (child, Some(node))));
        }
        Ok(Self {
            reach: reach(data, &influences),
            rest: ModelPose(rest),
            node_skins,
            influences,
            skins,
            clips,
            order,
            fixed: data.nodes.iter().map(|node| node.local_transform).collect(),
        })
    }

    #[must_use]
    pub fn clips(&self) -> &[ModelClip] {
        &self.clips
    }

    /// Each named clip and how many seconds it lasts. The first of two with one
    /// name is the one [`Self::clip`] finds.
    #[must_use]
    pub fn clip_lengths(&self) -> std::collections::BTreeMap<String, f32> {
        self.clips
            .iter()
            .rev()
            .filter_map(|clip| Some((clip.name.clone()?, clip.duration)))
            .collect()
    }

    #[must_use]
    pub fn clip(&self, name: &str) -> Option<&ModelClip> {
        self.clips
            .iter()
            .find(|clip| clip.name.as_deref() == Some(name))
    }

    #[must_use]
    pub const fn rest(&self) -> &ModelPose {
        &self.rest
    }

    /// The pose `time` seconds into a clip. What the clip leaves alone rests.
    #[must_use]
    pub fn sample(&self, clip: &ModelClip, time: f32) -> ModelPose {
        let mut pose = self.rest.clone();
        for channel in &clip.channels {
            if let Some(Some(placement)) = pose.0.get_mut(channel.node) {
                channel.apply(time, placement);
            }
        }
        pose
    }

    /// Every node's matrix in the model's space, in node order.
    #[must_use]
    pub fn node_matrices(&self, pose: &ModelPose) -> Vec<Mat4> {
        let mut matrices = self.fixed.clone();
        for &(node, parent) in &self.order {
            let local = pose
                .node(node)
                .map_or(self.fixed[node], NodePlacement::matrix);
            matrices[node] = parent.map_or(local, |parent| matrices[parent] * local);
        }
        matrices
    }

    /// For each of a skin's joints, what moves a vertex bound to it from where
    /// it was made to where the pose puts it. `None` for no such skin.
    #[must_use]
    pub fn joint_matrices(&self, skin: usize, nodes: &[Mat4]) -> Option<Vec<Mat4>> {
        let skin = self.skins.get(skin)?;
        skin.joints
            .iter()
            .zip(&skin.inverse_bind)
            .map(|(&joint, bind)| Some(*nodes.get(joint)? * *bind))
            .collect()
    }

    pub(super) fn node_skin(&self, node: usize) -> Option<usize> {
        self.node_skins.get(node).copied().flatten()
    }

    pub(super) fn influences(&self, mesh: usize, primitive: usize) -> &[ModelInfluence] {
        &self.influences[mesh][primitive]
    }

    /// A box around a skinned mesh as its joints place it. A vertex lies
    /// between where each of its joints alone would put it, so the box around
    /// all of those has it inside.
    pub(super) fn skinned_bounds(&self, mesh: usize, joints: &[Mat4]) -> Option<Bounds> {
        self.reach[mesh]
            .iter()
            .zip(joints)
            .filter_map(|(reach, joint)| Some(moved(*joint, (*reach)?)))
            .reduce(joined)
    }
}

pub(super) fn joined(a: Bounds, b: Bounds) -> Bounds {
    (a.0.min(b.0), a.1.max(b.1))
}

/// The box around a box that `matrix` has moved.
fn moved(matrix: Mat4, (min, max): Bounds) -> Bounds {
    let corner = |index: u8| {
        let pick = |bit: u8, low: f32, high: f32| if index & bit == 0 { low } else { high };
        matrix.transform_point3(Vec3::new(
            pick(1, min.x, max.x),
            pick(2, min.y, max.y),
            pick(4, min.z, max.z),
        ))
    };
    (1..8).fold((corner(0), corner(0)), |bounds, index| {
        joined(bounds, (corner(index), corner(index)))
    })
}

fn reach(data: &ModelData, influences: &[Vec<Vec<ModelInfluence>>]) -> Vec<Vec<Option<Bounds>>> {
    let mut meshes = Vec::with_capacity(data.meshes.len());
    for (mesh, influences) in data.meshes.iter().zip(influences) {
        let mut joints: Vec<Option<Bounds>> = Vec::new();
        for (primitive, influences) in mesh.iter().zip(influences) {
            for (vertex, influence) in primitive.vertices.iter().zip(influences) {
                let at = Vec3::from_array(vertex.position);
                for (&joint, &weight) in influence.joints.iter().zip(&influence.weights) {
                    if weight == 0.0 {
                        continue;
                    }
                    let joint = usize::from(joint);
                    if joints.len() <= joint {
                        joints.resize(joint + 1, None);
                    }
                    let bounds = joints[joint].map_or((at, at), |bounds| joined(bounds, (at, at)));
                    joints[joint] = Some(bounds);
                }
            }
        }
        meshes.push(joints);
    }
    meshes
}

fn check_influences(
    data: &ModelData,
    node_skins: &[Option<usize>],
    skins: &[ModelSkin],
    influences: &mut [Vec<Vec<ModelInfluence>>],
) -> Result<(), ModelRenderError> {
    let shaped = influences.len() == data.meshes.len()
        && data.meshes.iter().zip(&*influences).all(|(mesh, own)| {
            mesh.len() == own.len()
                && mesh
                    .iter()
                    .zip(own)
                    .all(|(primitive, own)| own.is_empty() || own.len() == primitive.vertices.len())
        });
    if !shaped {
        return Err(invalid("joint influences do not match the model's meshes"));
    }
    for influence in influences.iter_mut().flatten().flatten() {
        let total: f32 = influence.weights.iter().sum();
        if influence
            .weights
            .iter()
            .any(|weight| !(0.0..=1.0).contains(weight))
            || (total - 1.0).abs() > 1e-3
        {
            return Err(invalid("a vertex's joint shares must add to one"));
        }
        // An unused slot may name anything; the GPU still reads it.
        for (joint, weight) in influence.joints.iter_mut().zip(influence.weights) {
            if weight == 0.0 {
                *joint = 0;
            }
        }
    }
    for (node, skin) in data.nodes.iter().zip(node_skins) {
        let (Some(mesh), Some(skin)) = (node.mesh, *skin) else {
            continue;
        };
        let Some(skin) = skins.get(skin) else {
            return Err(invalid("a node names a skin the model does not have"));
        };
        let held = influences[mesh].iter().all(|primitive| {
            !primitive.is_empty()
                && primitive
                    .iter()
                    .flat_map(|influence| influence.joints)
                    .all(|joint| usize::from(joint) < skin.joints.len())
        });
        if !held {
            return Err(invalid("a skinned mesh needs joints its skin has"));
        }
    }
    Ok(())
}
