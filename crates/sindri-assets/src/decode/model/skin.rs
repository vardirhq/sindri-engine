//! Skins: which nodes move a mesh's vertices, and by how much each does.

use gltf::{
    Semantic,
    accessor::{DataType, Dimensions},
};

use super::{
    ModelMesh, ModelNode, ModelSkin,
    parse::{invalid, unsupported},
};
use crate::{AssetBytes, AssetDecodeError};

/// A vertex's four joints, as places in its skin's list, and their shares.
type Influences = (Vec<[u16; 4]>, Vec<[f32; 4]>);

pub(super) fn skin(
    bytes: &AssetBytes,
    blob: &[u8],
    skin: &gltf::Skin<'_>,
) -> Result<ModelSkin, AssetDecodeError> {
    let joints: Vec<_> = skin.joints().map(|joint| joint.index()).collect();
    if joints.is_empty() {
        return Err(invalid(
            bytes,
            format!("skin {} has no joints", skin.index()),
        ));
    }
    let inverse_bind = match skin.inverse_bind_matrices() {
        // The format's meaning for a skin that leaves them out.
        None => vec![super::IDENTITY; joints.len()],
        Some(accessor) => {
            if accessor.data_type() != DataType::F32
                || accessor.dimensions() != Dimensions::Mat4
                || accessor.normalized()
            {
                return Err(invalid(bytes, "inverse bind matrices must be float MAT4"));
            }
            skin.reader(|_| Some(blob))
                .read_inverse_bind_matrices()
                .ok_or_else(|| invalid(bytes, "skin has unreadable inverse bind matrices"))?
                .take(joints.len())
                .collect()
        }
    };
    if inverse_bind.len() != joints.len()
        || !inverse_bind
            .iter()
            .flatten()
            .flatten()
            .all(|v| v.is_finite())
    {
        return Err(invalid(
            bytes,
            format!(
                "skin {} needs a finite inverse bind matrix for each joint",
                skin.index()
            ),
        ));
    }
    Ok(ModelSkin {
        name: skin.name().map(str::to_owned),
        joints,
        inverse_bind,
    })
}

/// Empty lists for a primitive no skin moves.
pub(super) fn influences(
    bytes: &AssetBytes,
    blob: &[u8],
    primitive: &gltf::Primitive<'_>,
) -> Result<Influences, AssetDecodeError> {
    if primitive.get(&Semantic::Joints(1)).is_some() {
        return Err(unsupported(
            bytes,
            "at most four joints may move a vertex; limit influences when exporting",
        ));
    }
    let reader = primitive.reader(|_| Some(blob));
    let (joints, weights) = match (reader.read_joints(0), reader.read_weights(0)) {
        (None, None) => return Ok((Vec::new(), Vec::new())),
        (Some(joints), Some(weights)) => (joints.into_u16(), weights.into_f32()),
        _ => return Err(invalid(bytes, "JOINTS_0 and WEIGHTS_0 must come together")),
    };
    let joints: Vec<_> = joints.collect();
    let mut weights: Vec<_> = weights.collect();
    for weights in &mut weights {
        if !weights
            .iter()
            .all(|weight| weight.is_finite() && *weight >= 0.0)
        {
            return Err(invalid(
                bytes,
                "joint weights must be finite and not negative",
            ));
        }
        let total: f32 = weights.iter().sum();
        // Quantized shares rarely add to exactly one, and a vertex whose
        // shares are all zero would otherwise collapse to the origin.
        *weights = if total > 0.0 {
            weights.map(|weight| weight / total)
        } else {
            [1.0, 0.0, 0.0, 0.0]
        };
    }
    Ok((joints, weights))
}

pub(super) fn valid_format(semantic: &Semantic, accessor: &gltf::Accessor<'_>) -> bool {
    accessor.dimensions() == Dimensions::Vec4
        && match (semantic, accessor.data_type()) {
            (Semantic::Joints(_), DataType::U8 | DataType::U16)
            | (Semantic::Weights(_), DataType::F32) => !accessor.normalized(),
            (Semantic::Weights(_), DataType::U8 | DataType::U16) => accessor.normalized(),
            _ => false,
        }
}

/// Every skinned node's mesh says which joints move it, and only ones its
/// skin has.
pub(super) fn validate(
    bytes: &AssetBytes,
    nodes: &[ModelNode],
    meshes: &[ModelMesh],
    skins: &[ModelSkin],
) -> Result<(), AssetDecodeError> {
    for (index, node) in nodes.iter().enumerate() {
        let (Some(skin), Some(mesh)) = (node.skin, node.mesh) else {
            continue;
        };
        let (Some(skin), Some(mesh)) = (skins.get(skin), meshes.get(mesh)) else {
            return Err(invalid(
                bytes,
                format!("node {index} has no such skin or mesh"),
            ));
        };
        for primitive in &mesh.primitives {
            if primitive.joints.len() != primitive.positions.len()
                || primitive.weights.len() != primitive.positions.len()
            {
                return Err(invalid(
                    bytes,
                    format!(
                        "node {index} is skinned, but its mesh does not name joints for every vertex"
                    ),
                ));
            }
            // A joint with no share may name anything: exporters leave junk.
            let missing = primitive
                .joints
                .iter()
                .flatten()
                .zip(primitive.weights.iter().flatten())
                .any(|(&joint, &weight)| weight > 0.0 && usize::from(joint) >= skin.joints.len());
            if missing {
                return Err(invalid(
                    bytes,
                    format!("node {index}'s mesh names a joint its skin does not have"),
                ));
            }
        }
    }
    Ok(())
}
