#![cfg(feature = "render")]

use sindri::assets::{AssetBytes, AssetDecoder, ModelAsset, ModelAssetDecoder};
use sindri::core::AssetId;
use sindri::render::ModelIndexData;

fn asset() -> ModelAsset {
    ModelAssetDecoder
        .decode(AssetBytes::new(
            AssetId::new("models/test.glb").unwrap(),
            include_bytes!("../../sindri-assets/tests/fixtures/models/static-model.glb").to_vec(),
        ))
        .unwrap()
}

#[test]
fn decoder_to_renderer_bridge_retains_hierarchy_indices_and_textures() {
    let prepared = sindri::model::prepare(asset()).unwrap();
    let data = prepared.resource.data();
    assert_eq!(data.nodes.len(), 4);
    assert_eq!(data.nodes[1].name.as_deref(), Some("child"));
    assert_eq!(data.nodes[0].children, [1, 2]);
    assert_eq!(data.meshes[0].len(), 2);
    assert!(matches!(data.meshes[0][0].indices, ModelIndexData::U16(_)));
    assert!(matches!(data.meshes[0][1].indices, ModelIndexData::U32(_)));
    assert_eq!(data.images[0].rgba, [255, 128, 0, 255]);
    assert_eq!(data.surfaces[1].texture, Some(0));
    assert!((data.surfaces[0].metallic - 0.3).abs() < 1e-6);
    assert!((data.surfaces[0].roughness - 0.7).abs() < 1e-6);
    let child = prepared
        .resource
        .instances()
        .iter()
        .find(|instance| instance.node == 1)
        .unwrap();
    assert!(
        (child.transform.w_axis.y - 3.0).abs() < 1e-6,
        "glTF stays Y-up"
    );
}

#[test]
fn bridge_reports_bad_attributes_and_preserves_import_warnings() {
    let mut bad = asset();
    bad.meshes[0].primitives[0].normals.clear();
    assert!(
        sindri::model::prepare(bad)
            .unwrap_err()
            .to_string()
            .contains("attribute counts")
    );
    let mut warned = asset();
    warned.warnings.push("unsupported optional feature".into());
    assert_eq!(
        sindri::model::prepare(warned).unwrap().warnings,
        ["unsupported optional feature"]
    );
}

#[test]
fn a_rigged_model_brings_its_joints_and_clips() {
    let arm = ModelAssetDecoder
        .decode(AssetBytes::new(
            AssetId::new("models/arm.glb").unwrap(),
            include_bytes!("../../sindri-assets/tests/fixtures/models/rigged-arm.glb").to_vec(),
        ))
        .unwrap();
    let model = sindri::model::prepare(arm).unwrap().resource;
    let rig = model.rig().expect("a rig");
    let bend = rig.clip("bend").unwrap();
    assert!((bend.duration - 2.0).abs() < f32::EPSILON);

    // Bent a quarter turn about an elbow one up, the tip lies one to the left.
    let pose = rig.sample(bend, 1.0);
    let joints = rig.joint_matrices(0, &rig.node_matrices(&pose)).unwrap();
    let tip = joints[1].transform_point3(glam::Vec3::Y * 2.0);
    assert!(
        tip.abs_diff_eq(glam::Vec3::new(-1.0, 1.0, 0.0), 1e-5),
        "{tip}"
    );

    // What culling tests has to hold the arm wherever it is bent to.
    let (min, max) = model.posed_bounds(Some(&pose)).unwrap();
    for vertex in &model.data().meshes[0][0].vertices {
        let at = glam::Vec3::from_array(vertex.position);
        let share = at.y / 2.0;
        let moved =
            joints[0].transform_point3(at) * (1.0 - share) + joints[1].transform_point3(at) * share;
        assert!(moved.cmpge(min - 1e-5).all() && moved.cmple(max + 1e-5).all());
    }
    assert!(min.x < -0.9 && model.bounds().unwrap().0.x > -0.3);
}

#[test]
fn scenery_has_no_rig_to_pose() {
    let model = sindri::model::prepare(asset()).unwrap().resource;
    assert!(model.rig().is_none());
}
