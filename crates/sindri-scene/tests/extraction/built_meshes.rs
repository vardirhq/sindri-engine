//! What scripts have built is drawn where its entity is, as a model is.

use glam::Vec3;
use sindri_core::{EntityId, World};
use sindri_render::{FrameCommand, FramePass};
use sindri_scene::{BuiltMeshes, CameraView, SceneExtractor, SceneRuntime, TextureBindings};

use crate::support::{VIEWPORT, document, world_from};

/// A camera at the origin looking down -Z, and a house at `z`.
fn world(z: f32, material: &str) -> World {
    world_from(&document(&format!(
        r#"{{ "id": "camera", "transform_3d": {{ "position": [0, 0, 0] }},
             "components": {{ "sindri.camera": {{ "projection": "perspective",
               "vertical_fov_degrees": 60.0, "near": 0.1, "far": 100.0 }} }} }},
           {{ "id": "house", "transform_3d": {{ "position": [0, 0, {z}] }},
             "components": {{ {material} }} }}"#
    )))
}

fn house(world: &World) -> EntityId {
    world
        .entities()
        .map(|(entity, _)| entity)
        .last()
        .expect("the house is the last entity")
}

fn built(world: &World) -> BuiltMeshes {
    let mut meshes = BuiltMeshes::default();
    meshes.begin();
    let corners = [Vec3::ZERO, Vec3::X, Vec3::Y];
    meshes.building().unwrap().triangle(corners).unwrap();
    meshes.finish(house(world)).unwrap();
    meshes
}

fn drawn(world: &World, meshes: &BuiltMeshes) -> Vec<FramePass> {
    SceneExtractor::new()
        .unwrap()
        .extract_animated(
            world,
            VIEWPORT,
            CameraView::default(),
            &TextureBindings::new(),
            SceneRuntime::default().with_meshes(meshes),
        )
        .unwrap()
        .passes()
        .iter()
        .filter(|pass| matches!(pass.command, FrameCommand::Model { .. }))
        .cloned()
        .collect()
}

#[test]
fn a_built_mesh_is_drawn_at_its_entity_and_culled_out_of_view() {
    let ahead = world(-10.0, "");
    let passes = drawn(&ahead, &built(&ahead));
    assert_eq!(passes.len(), 1);
    let FrameCommand::Model { model, .. } = &passes[0].command else {
        unreachable!("only models were kept");
    };
    assert_eq!(model.transform_point3(Vec3::ZERO), Vec3::Z * -10.0);
    assert!(passes[0].material.is_none(), "the mesh's own surface");

    let behind = world(10.0, "");
    assert!(drawn(&behind, &built(&behind)).is_empty());
}

#[test]
fn a_glow_replaces_the_emission_and_keeps_the_rest_of_the_material() {
    let world = world(
        -10.0,
        r#""sindri.material": { "base_color": [0.5, 0.5, 0.5, 1.0], "roughness": 0.25 }"#,
    );
    let mut meshes = built(&world);
    meshes.set_glow(house(&world), [3.0, 1.0, 0.0]).unwrap();
    let material = drawn(&world, &meshes)[0].material.unwrap();
    assert_eq!(
        material.emissive.map(f32::to_bits),
        [3.0_f32, 1.0, 0.0].map(f32::to_bits)
    );
    assert_eq!(material.roughness.to_bits(), 0.25_f32.to_bits());
    assert_eq!(material.base_color[0].to_bits(), 0.5_f32.to_bits());
}
