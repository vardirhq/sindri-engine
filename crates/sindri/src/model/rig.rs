//! The parts of a decoded model that move.

use glam::{Mat4, Quat, Vec3};
use sindri_assets::{ModelAnimation, ModelAsset, ModelKeys, ModelRest};
use sindri_render::{
    ClipChannel, ClipKeys, ModelClip, ModelInfluence, ModelRigParts, ModelSkin, NodePlacement,
};

/// `None` for a model that has neither joints nor clips, so nothing works out
/// a pose for scenery.
pub(super) fn parts(asset: &ModelAsset) -> Option<ModelRigParts> {
    if asset.skins.is_empty() && asset.animations.is_empty() {
        return None;
    }
    Some(ModelRigParts {
        rest: asset
            .nodes
            .iter()
            .map(|node| node.rest.map(placement))
            .collect(),
        node_skins: asset.nodes.iter().map(|node| node.skin).collect(),
        influences: asset
            .meshes
            .iter()
            .map(|mesh| {
                let primitives = mesh.primitives.iter();
                primitives
                    .map(|primitive| {
                        let vertices = primitive.joints.iter().zip(&primitive.weights);
                        vertices
                            .map(|(&joints, &weights)| ModelInfluence { joints, weights })
                            .collect()
                    })
                    .collect()
            })
            .collect(),
        skins: asset
            .skins
            .iter()
            .map(|skin| ModelSkin {
                joints: skin.joints.clone(),
                inverse_bind: skin
                    .inverse_bind
                    .iter()
                    .map(Mat4::from_cols_array_2d)
                    .collect(),
            })
            .collect(),
        clips: asset.animations.iter().map(clip).collect(),
    })
}

fn placement(rest: ModelRest) -> NodePlacement {
    NodePlacement {
        translation: Vec3::from_array(rest.translation),
        rotation: Quat::from_array(rest.rotation).normalize(),
        scale: Vec3::from_array(rest.scale),
    }
}

fn clip(animation: &ModelAnimation) -> ModelClip {
    let vectors = |values: &[[f32; 3]]| values.iter().copied().map(Vec3::from_array).collect();
    ModelClip {
        name: animation.name.clone(),
        duration: animation.duration,
        channels: animation
            .channels
            .iter()
            .map(|channel| ClipChannel {
                node: channel.node,
                times: channel.times.clone(),
                keys: match &channel.keys {
                    ModelKeys::Translation(values) => ClipKeys::Translation(vectors(values)),
                    ModelKeys::Scale(values) => ClipKeys::Scale(vectors(values)),
                    ModelKeys::Rotation(values) => ClipKeys::Rotation(
                        values
                            .iter()
                            .map(|turn| Quat::from_array(*turn).normalize())
                            .collect(),
                    ),
                },
                step: channel.step,
            })
            .collect(),
    }
}
