//! Particles that land, in a whole session: the pool asks the same physics the
//! scene's bodies stand in, so snow lies on the ground the hero walks on.

use serde_json::json;
use sindri_core::{EntityData, SceneComponent, Transform3D, World};
use sindri_decay::ScriptSources;
use sindri_platform::InputState;
use sindri_runtime::Session;
use sindri_scene::{ParticlesComponent, SceneExtractor};

fn thing(at: [f32; 3], components: &[(&str, serde_json::Value)]) -> EntityData {
    EntityData {
        transform_3d: Some(Transform3D {
            position: at,
            ..Transform3D::default()
        }),
        components: components
            .iter()
            .map(|(name, value)| ((*name).to_owned(), value.clone()))
            .collect(),
        ..EntityData::default()
    }
}

#[test]
fn snow_lies_on_the_ground_and_falls_past_what_moves() {
    let mut world = World::default();
    let components = SceneExtractor::new().unwrap().components().clone();
    let solid = |half: [f32; 2]| {
        let mut collider = components
            .default_payload("sindri.physics2d.collider")
            .unwrap()
            .clone();
        collider["pieces"][0]["shape"]["half_extents"] = json!(half);
        collider
    };
    world.spawn(thing(
        [0.0, -1.0, 0.0],
        &[("sindri.physics2d.collider", solid([10.0, 0.5]))],
    ));
    let mut moved = components
        .default_payload("sindri.physics2d.rigid_body")
        .unwrap()
        .clone();
    moved["kind"] = json!("kinematic_position");
    // Someone standing in it, who snow does not hang on to.
    world.spawn(thing(
        [0.0, 1.0, 0.0],
        &[
            ("sindri.physics2d.rigid_body", moved),
            ("sindri.physics2d.collider", solid([0.5, 0.5])),
        ],
    ));
    world.spawn(thing(
        [0.0, 3.0, 0.0],
        &[(
            ParticlesComponent::TYPE_NAME,
            json!({
                "texture": "flake.png", "rate": 60.0, "lifetime": 5.0, "lifetime_spread": 0.0,
                "speed": 3.0, "direction": 270.0, "spread": 20.0, "size": 0.1,
                "turbulence": 0.5, "landing": "settle"
            }),
        )],
    ));
    let mut session = Session::with_sources(components, ScriptSources::new());
    for _ in 0..180 {
        let report = session
            .step(
                &mut world,
                &InputState::default(),
                (640.0, 360.0),
                1.0 / 60.0,
            )
            .expect("the scene steps");
        assert!(report.problems.is_empty(), "{:?}", report.problems);
    }
    let flecks = session.effects().flecks();
    let lying: Vec<f32> = flecks
        .iter()
        .filter(|fleck| fleck.resting)
        .map(|fleck| fleck.position[1])
        .collect();
    assert!(lying.len() > 30, "{} of {}", lying.len(), flecks.len());
    // The ground's top is at -0.5, and a flake lies on its edge.
    assert!(
        lying.iter().all(|height| (height + 0.45).abs() < 0.01),
        "{lying:?}"
    );
    assert!(flecks.iter().all(|fleck| fleck.position[1] > -0.5));
}
