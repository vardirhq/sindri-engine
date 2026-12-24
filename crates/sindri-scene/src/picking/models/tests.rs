//! Viewport points against models and surfaces, seen straight down Z.

use std::{collections::BTreeMap, sync::Arc};

use serde_json::{Value, json};
use sindri_core::{AssetId, EntityData, Transform3D};
use sindri_render::{
    ModelData, ModelGeometry, ModelHierarchyNode, ModelIndexData, ModelVertex, RenderModel,
};

use super::*;

const MIDDLE: [f32; 2] = [0.5, 0.5];

/// With no camera at all, near is z = 0, far is z = 1, and the viewport spans
/// -1 to 1: a triangle drawn must face -Z to be seen.
const VIEW: Mat4 = Mat4::IDENTITY;

/// A triangle whose square corner is at its middle, reaching up and right.
fn wedge() -> Arc<RenderModel> {
    let vertex = |x, y| ModelVertex {
        position: [x, y, 0.0],
        normal: [0.0, 0.0, -1.0],
        uv: [0.0; 2],
        color: ModelVertex::PLAIN,
    };
    let data = ModelData {
        nodes: vec![ModelHierarchyNode {
            name: None,
            local_transform: Mat4::IDENTITY,
            children: vec![],
            mesh: Some(0),
        }],
        roots: vec![0],
        meshes: vec![vec![ModelGeometry {
            vertices: vec![vertex(0.0, 0.0), vertex(0.0, 0.8), vertex(0.8, 0.0)],
            indices: ModelIndexData::U16(vec![0, 1, 2]),
            material: None,
        }]],
        ..ModelData::default()
    };
    Arc::new(RenderModel::new(data).unwrap())
}

fn spawn(world: &mut World, depth: f32, kind: &str, payload: Value) -> EntityId {
    world.spawn(EntityData {
        transform_3d: Some(Transform3D {
            position: [0.0, 0.0, depth],
            ..Transform3D::default()
        }),
        components: BTreeMap::from([(kind.to_owned(), payload)]),
        ..EntityData::default()
    })
}

#[test]
fn a_model_is_picked_by_its_triangles_and_in_depth_order() {
    let mut scene = SceneExtractor::new().unwrap();
    let mut world = World::default();
    let asset = json!({ "asset": "wedge.glb" });
    let far = spawn(&mut world, 0.8, "sindri.model", asset.clone());
    let pick = |scene: &SceneExtractor, world: &World, point| {
        scene.pick_world(world, None, VIEW, point).unwrap()
    };
    assert_eq!(pick(&scene, &world, [0.6, 0.4]), None, "not loaded yet");
    scene.bind_model(AssetId::new("wedge.glb").unwrap(), wedge());
    assert_eq!(pick(&scene, &world, [0.6, 0.4]), Some(far));
    // Inside the box around it, but past its slope.
    assert_eq!(pick(&scene, &world, [0.85, 0.15]), None);

    let near = spawn(&mut world, 0.3, "sindri.model", asset);
    assert_eq!(pick(&scene, &world, [0.6, 0.4]), Some(near));
    let sprite = json!({ "texture": "procedural:checkerboard", "space": "world" });
    let behind = spawn(&mut world, 0.5, "sindri.sprite", sprite.clone());
    assert_eq!(pick(&scene, &world, [0.6, 0.4]), Some(near));
    assert_eq!(pick(&scene, &world, [0.4, 0.6]), Some(behind));
    let before = spawn(&mut world, 0.1, "sindri.sprite", sprite);
    assert_eq!(pick(&scene, &world, [0.6, 0.4]), Some(before));
}

#[test]
fn the_surface_under_a_point_is_the_nearest_solid_thing() {
    let mut scene = SceneExtractor::new().unwrap();
    scene.bind_model(AssetId::new("wedge.glb").unwrap(), wedge());
    let mut world = World::default();
    let under = |scene: &SceneExtractor, world: &World, point| {
        scene.surface_under(world, None, VIEW, point).unwrap()
    };
    assert_eq!(under(&scene, &world, MIDDLE), None);
    let surface = json!({
        "primitive": "surface",
        "texture": "procedural:checkerboard",
        "surface": {
            "vertices": [[-1, -1, 0], [1, -1, 0], [1, 1, 0], [-1, 1, 0]],
            "uvs": [[0, 0], [1, 0], [1, 1], [0, 1]],
            "indices": [0, 1, 2, 0, 2, 3]
        }
    });
    let floor = spawn(&mut world, 0.6, "sindri.mesh", surface);
    let point = [0.6, 0.4];
    let at = |z| Vec3::new(0.2, 0.2, z);
    assert!(
        under(&scene, &world, point)
            .unwrap()
            .abs_diff_eq(at(0.6), 1e-5)
    );
    assert_eq!(
        scene.pick_world(&world, None, VIEW, point).unwrap(),
        Some(floor)
    );
    spawn(
        &mut world,
        0.4,
        "sindri.model",
        json!({ "asset": "wedge.glb" }),
    );
    assert!(
        under(&scene, &world, point)
            .unwrap()
            .abs_diff_eq(at(0.4), 1e-5)
    );
    // Beside the wedge the floor is met again.
    let beside = under(&scene, &world, [0.4, 0.4]).unwrap();
    assert!(beside.abs_diff_eq(Vec3::new(-0.2, 0.2, 0.6), 1e-5));
}

#[test]
fn a_sphere_is_round_to_a_click() {
    let scene = SceneExtractor::new().unwrap();
    let mut world = World::default();
    let sphere = json!({ "primitive": "sphere", "texture": "procedural:checkerboard" });
    let ball = spawn(&mut world, 0.5, "sindri.mesh", sphere);
    let pick = |point| scene.pick_world(&world, None, VIEW, point).unwrap();
    assert_eq!(pick(MIDDLE), Some(ball));
    assert_eq!(pick([0.7, 0.5]), Some(ball));
    assert_eq!(pick([0.7, 0.7]), None, "past the round, inside the box");
    let front = scene.surface_under(&world, None, VIEW, MIDDLE).unwrap();
    assert!(front.unwrap().abs_diff_eq(Vec3::ZERO, 1e-5));
}
