//! What scripts build belongs to the run: it goes with its entity, and going
//! back to a checkpoint brings it back.

use serde_json::json;
use sindri_core::{EntityData, EntityId, SceneComponent, World};
use sindri_decay::{ScriptComponent, ScriptSources};
use sindri_platform::InputState;
use sindri_runtime::Session;
use sindri_scene::SceneExtractor;

const HOUSE: &str = "
script House {
    fn start() {
        Mesh.begin();
        Mesh.triangle(Vec3(0.0, 0.0, 0.0), Vec3(1.0, 0.0, 0.0), Vec3(0.0, 1.0, 0.0));
        Mesh.finish(this.entity);
    }
}
";

fn playing() -> (Session, World, EntityId) {
    let mut extractor = SceneExtractor::new().expect("the engine's components register");
    extractor
        .register::<ScriptComponent>("Script")
        .expect("sindri.script registers");
    let mut sources = ScriptSources::new();
    sources.insert("house.decay", HOUSE);
    let mut world = World::default();
    let house = world.spawn(EntityData {
        components: std::iter::once((
            ScriptComponent::TYPE_NAME.to_owned(),
            json!({ "source": "house.decay", "script": "House" }),
        ))
        .collect(),
        ..EntityData::default()
    });
    let session = Session::with_sources(extractor.components().clone(), sources);
    (session, world, house)
}

fn step(session: &mut Session, world: &mut World) {
    let report = session
        .step(world, &InputState::default(), (640.0, 360.0), 1.0 / 60.0)
        .expect("a step runs");
    assert!(
        report.scripts.failures.is_empty(),
        "{:?}",
        report.scripts.failures
    );
}

#[test]
fn a_mesh_goes_with_its_entity_and_comes_back_with_a_checkpoint() {
    let (mut session, mut world, house) = playing();
    step(&mut session, &mut world);
    assert_eq!(session.meshes().len(), 1);
    let (then, before) = (world.clone(), session.checkpoint());

    world.despawn_recursive(house).expect("the house is there");
    step(&mut session, &mut world);
    assert!(session.meshes().is_empty(), "its mesh went with it");

    session.restore(&before);
    world = then;
    step(&mut session, &mut world);
    assert_eq!(session.meshes().len(), 1);
}
