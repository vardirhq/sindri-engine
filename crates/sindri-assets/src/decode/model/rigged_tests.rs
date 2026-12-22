//! Skins and clips, read from a two-joint arm that bends at the elbow.

use super::*;
use crate::{AssetBytes, AssetDecodeError, AssetDecoder};
use sindri_core::{AssetId, AssetLoadErrorKind};

const FIXTURE: &[u8] = include_bytes!("../../../tests/fixtures/models/rigged-arm.glb");

fn decode(edit: impl FnOnce(&mut serde_json::Value)) -> Result<ModelAsset, AssetDecodeError> {
    let data = super::tests::modified_glb(FIXTURE, edit);
    ModelAssetDecoder.decode(AssetBytes::new(
        AssetId::new("models/arm.glb").unwrap(),
        data,
    ))
}

#[test]
fn a_skin_names_its_joints_and_every_vertex_its_shares() {
    let model = decode(|_| {}).unwrap();
    assert!(model.warnings.is_empty(), "{:?}", model.warnings);
    let [skin] = &model.skins[..] else {
        panic!("one skin: {:?}", model.skins);
    };
    let names: Vec<_> = skin
        .joints
        .iter()
        .map(|&joint| model.nodes[joint].name.as_deref().unwrap())
        .collect();
    assert_eq!(names, ["shoulder", "elbow"]);
    // The elbow is one up, so binding brings the mesh one down to it.
    assert!((skin.inverse_bind[1][3][1] + 1.0).abs() < f32::EPSILON);
    let arm = model.nodes.iter().find(|node| node.mesh.is_some()).unwrap();
    assert_eq!(arm.skin, Some(0));
    let primitive = &model.meshes[0].primitives[0];
    assert_eq!(primitive.joints.len(), primitive.positions.len());
    for (position, (joints, weights)) in primitive
        .positions
        .iter()
        .zip(primitive.joints.iter().zip(&primitive.weights))
    {
        assert!((weights.iter().sum::<f32>() - 1.0).abs() < 1e-6);
        assert_eq!(joints[..2], [0, 1]);
        // All shoulder at the bottom, all elbow at the top, half at the bend.
        let elbow = (position[1] / 2.0).clamp(0.0, 1.0);
        assert!(
            (weights[1] - elbow).abs() < 1e-6,
            "{position:?} {weights:?}"
        );
    }
}

#[test]
fn a_clip_keeps_its_name_length_and_keys() {
    let model = decode(|_| {}).unwrap();
    let names: Vec<_> = model
        .animations
        .iter()
        .map(|clip| clip.name.as_deref())
        .collect();
    assert_eq!(names, [Some("bend"), Some("snap")]);
    let bend = &model.animations[0];
    assert!((bend.duration - 2.0).abs() < f32::EPSILON);
    let [channel] = &bend.channels[..] else {
        panic!("one channel");
    };
    assert_eq!(model.nodes[channel.node].name.as_deref(), Some("elbow"));
    assert_eq!(channel.times.len(), 3);
    assert!((channel.times[1] - 1.0).abs() < f32::EPSILON);
    assert!(!channel.step);
    let ModelKeys::Rotation(turns) = &channel.keys else {
        panic!("a rotation");
    };
    assert!((turns[1][2] - std::f32::consts::FRAC_1_SQRT_2).abs() < 1e-6);
    let snap = &model.animations[1];
    assert!(snap.channels[0].step);
    assert!(matches!(&snap.channels[0].keys, ModelKeys::Translation(at) if at.len() == 2));
}

/// A model that drew before clips were read still loads, minus the part that
/// cannot be played.
#[test]
fn what_a_clip_cannot_play_is_left_out_and_said() {
    let model = decode(|json| {
        json["animations"][0]["samplers"][0]["interpolation"] = "CUBICSPLINE".into();
    })
    .unwrap();
    assert!(model.animations[0].channels.is_empty());
    assert!(model.warnings[0].contains("'bend'") && model.warnings[0].contains("cubic"));
    assert_eq!(model.animations[1].channels.len(), 1);
}

#[test]
fn a_rig_that_does_not_add_up_is_refused() {
    let refused = |edit: fn(&mut serde_json::Value), says: &str| {
        let error = decode(edit).unwrap_err();
        assert_eq!(error.kind(), AssetLoadErrorKind::InvalidData, "{error}");
        assert!(error.message().contains(says), "{error}");
    };
    refused(
        |json| json["skins"][0]["joints"] = serde_json::json!([1]),
        "names a joint its skin does not have",
    );
    refused(
        |json| {
            json["meshes"][0]["primitives"][0]["attributes"]
                .as_object_mut()
                .unwrap()
                .remove("WEIGHTS_0");
        },
        "come together",
    );
    refused(
        |json| {
            let attributes = json["meshes"][0]["primitives"][0]["attributes"]
                .as_object_mut()
                .unwrap();
            attributes.remove("WEIGHTS_0");
            attributes.remove("JOINTS_0");
        },
        "does not name joints",
    );
    // Times and values that do not pair up.
    refused(
        |json| {
            json["animations"][0]["samplers"][0]["input"] =
                json["animations"][1]["samplers"][0]["input"].clone();
        },
        "each key time",
    );
    refused(
        |json| {
            json["animations"][0]["samplers"][0]["output"] =
                json["animations"][1]["samplers"][0]["output"].clone();
        },
        "wrong format",
    );
}

#[test]
fn a_skinned_mesh_offers_no_collision_shape() {
    let error = decode(|_| {})
        .unwrap()
        .collision_mesh(ModelCollisionLimits::default())
        .unwrap_err();
    assert!(error.to_string().contains("no fixed shape"), "{error}");
}
