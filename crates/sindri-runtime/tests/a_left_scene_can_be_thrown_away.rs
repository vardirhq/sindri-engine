//! A scene a game has left can be thrown away.
//!
//! Leaving a scene switches it off rather than unloading it, so going back
//! finds it as it was. A game that never goes back — one level after another —
//! would otherwise hold every scene it has ever played, and every frame would
//! walk all of them. `Scene.unload` lets it say so.

use serde_json::json;
use sindri_core::{ComponentSchemaRegistry, LoadedScenes, SceneComponent, SceneDocument, World};
use sindri_decay::{ScriptComponent, ScriptSources};
use sindri_platform::InputState;
use sindri_runtime::Session;
use sindri_scene::SceneExtractor;

/// A scene holding one entity, `name`, running the `Door` script, which does
/// what `door` says on its first frame.
fn scene(name: &str) -> SceneDocument {
    SceneDocument::from_json(
        &json!({
            "format_version": 10,
            "entities": [{
                "id": "door",
                "name": name,
                "components": {
                    ScriptComponent::TYPE_NAME: { "source": "door.decay", "script": "Door" },
                },
            }],
        })
        .to_string(),
    )
    .unwrap_or_else(|error| panic!("the scene parses: {error}"))
}

fn registry() -> ComponentSchemaRegistry {
    let mut extractor = SceneExtractor::new().expect("the engine's components register");
    extractor
        .register::<ScriptComponent>("Script")
        .expect("sindri.script registers");
    extractor.components().clone()
}

/// A world playing "farm", with "house" reachable, both running `door`.
fn farm(door: &str) -> (World, Session) {
    let mut world = World::default();
    let mut loaded = LoadedScenes::new();
    loaded
        .enter(&mut world, "farm", &scene("Farm Door"))
        .expect("the farm loads");
    let mut sources = ScriptSources::new();
    sources.insert("door.decay", door);
    let session = Session::with_sources(registry(), sources).with_scenes(
        vec![
            ("farm".to_owned(), scene("Farm Door")),
            ("house".to_owned(), scene("House Door")),
        ],
        loaded,
    );
    (world, session)
}

fn step(world: &mut World, session: &mut Session) {
    let report = session
        .step(world, &InputState::default(), (640.0, 360.0), 1.0 / 60.0)
        .expect("a step runs");
    assert!(
        report.scripts.failures.is_empty(),
        "{:?}",
        report.scripts.failures
    );
}

fn holds(world: &World, name: &str) -> bool {
    world
        .entities()
        .any(|(_, data)| data.name.as_deref() == Some(name))
}

#[test]
fn a_scene_left_and_thrown_away_in_one_frame_is_gone() {
    let (mut world, mut session) = farm(
        r#"
        script Door {
            fn update(dt: f32) {
                if Scene.current() == "farm" {
                    Scene.restart("house");
                    Scene.unload(Scene.current());
                }
            }
        }
        "#,
    );
    step(&mut world, &mut session);
    assert_eq!(session.scene(), Some("house"));
    assert!(holds(&world, "House Door"));
    assert!(
        !holds(&world, "Farm Door"),
        "the farm was thrown away, not switched off"
    );
}

#[test]
fn a_scene_left_without_being_thrown_away_stays() {
    let (mut world, mut session) = farm(
        r#"
        script Door {
            fn update(dt: f32) {
                if Scene.current() == "farm" { Scene.go("house"); }
            }
        }
        "#,
    );
    step(&mut world, &mut session);
    assert_eq!(session.scene(), Some("house"));
    assert!(
        holds(&world, "Farm Door"),
        "switched off, kept for going back"
    );
}

/// A game playing nothing has no meaning, so the scene being played is kept
/// whoever asks; a scene the world does not hold is no matter either.
#[test]
fn the_scene_being_played_is_never_thrown_away() {
    let (mut world, mut session) = farm(
        r#"
        script Door {
            fn update(dt: f32) {
                Scene.unload(Scene.current());
                Scene.unload("nowhere");
            }
        }
        "#,
    );
    step(&mut world, &mut session);
    assert_eq!(session.scene(), Some("farm"));
    assert!(holds(&world, "Farm Door"));
}
