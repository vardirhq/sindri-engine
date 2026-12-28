//! A scene that is left and gone back to is as it was, and its scripts are in
//! the middle of what they were doing. That is what makes a pause screen a
//! scene of its own.

use serde_json::json;
use sindri_core::{ComponentSchemaRegistry, LoadedScenes, SceneComponent, SceneDocument, World};
use sindri_decay::{ScriptComponent, ScriptSources};
use sindri_platform::InputState;
use sindri_runtime::Session;
use sindri_scene::SceneExtractor;

const SCRIPTS: &str = r#"
state Seen {
    var step: number = 0.0;
    var starts: number = 0.0;
    var count: number = 0.0;
    var half: number = 0.0;
    var heard: number = 0.0;
    var lamp_starts: number = 0.0;
    var lamp_count: number = 0.0;
}

event Knock();

// In the fight: counts, and has a tween under way.
script Fight {
    var count: number = 0.0;
    var rise: NumberTween? = null;

    fn start() {
        Seen.starts += 1.0;
        this.rise = Tween.number(0.0, 1.0, 1.0, "linear");
    }

    fn update(dt: number) {
        this.count += 1.0;
        Seen.count = this.count;
        let rise = this.rise;
        if rise != null { Seen.half = Tween.number_value(rise); }
        Seen.step += 1.0;
        if Seen.step == 30.0 { Scene.go("pause"); }
    }

    on Knock() { Seen.heard += 1.0; }
}

// Switched off by a script, and on again: that is forgotten, as ever.
script Lamp {
    var count: number = 0.0;

    fn start() { Seen.lamp_starts += 1.0; }

    fn update(dt: number) {
        this.count += 1.0;
        Seen.lamp_count = this.count;
    }
}

script Switch {
    fn update(dt: number) {
        if Seen.step == 10.0 { World.set_active(World.find("lamp"), false); }
        if Seen.step == 20.0 { World.set_active(World.find("lamp"), true); }
        // And off as the scene is left, so it has nothing to come back to.
        if Seen.step == 30.0 { World.set_active(World.find("lamp"), false); }
        if Seen.step == 50.0 { World.set_active(World.find("lamp"), true); }
    }
}

script Pause {
    var waited: number = 0.0;

    fn update(dt: number) {
        Knock.emit();
        this.waited += 1.0;
        if this.waited < 40.0 { return; }
        this.waited = 0.0;
        AGAIN
    }
}
"#;

fn scene(scripted: &[(&str, &str)]) -> SceneDocument {
    let entities: Vec<_> = scripted
        .iter()
        .map(|(id, script)| {
            json!({
                "id": id,
                "name": id,
                "components": {
                    ScriptComponent::TYPE_NAME: { "source": "all.decay", "script": script },
                },
            })
        })
        .collect();
    let document = json!({ "format_version": 10, "entities": entities });
    SceneDocument::from_json(&document.to_string()).expect("the scene parses")
}

fn registry() -> ComponentSchemaRegistry {
    let mut extractor = SceneExtractor::new().expect("the engine's components register");
    extractor
        .register::<ScriptComponent>("Script")
        .expect("sindri.script registers");
    extractor.components().clone()
}

/// A run in the yard, whose pause screen does `again` when it has waited.
fn yard(again: &str) -> (World, Session) {
    let yard = scene(&[("fight", "Fight"), ("switch", "Switch"), ("lamp", "Lamp")]);
    let mut world = World::default();
    let mut loaded = LoadedScenes::new();
    loaded
        .enter(&mut world, "yard", &yard)
        .expect("the yard loads");
    let mut sources = ScriptSources::new();
    sources.insert("all.decay", SCRIPTS.replace("AGAIN", again));
    let scenes = vec![
        ("yard".to_owned(), yard),
        ("pause".to_owned(), scene(&[("menu", "Pause")])),
    ];
    let session = Session::with_sources(registry(), sources).with_scenes(scenes, loaded);
    (world, session)
}

fn steps(world: &mut World, session: &mut Session, count: usize) {
    for _ in 0..count {
        let report = session
            .step(world, &InputState::default(), (640.0, 360.0), 1.0 / 60.0)
            .expect("a step runs");
        let failures = &report.scripts.failures;
        assert!(failures.is_empty(), "{failures:?}");
    }
}

fn seen(session: &mut Session, name: &str) -> f64 {
    session.blackboard_mut().get(&format!("Seen.{name}"), 0.0)
}

fn is(session: &mut Session, name: &str, wanted: f64) {
    let got = seen(session, name);
    assert!((got - wanted).abs() < 0.001, "{name}: {got}, not {wanted}");
}

#[test]
fn a_script_goes_on_from_where_it_was() {
    let (mut world, mut session) = yard(r#"Scene.go("yard");"#);
    steps(&mut world, &mut session, 30);
    assert_eq!(session.scene(), Some("pause"));
    let half = seen(&mut session, "half");
    assert!(half > 0.4 && half < 0.6, "{half}");
    steps(&mut world, &mut session, 40);
    assert_eq!(session.scene(), Some("yard"));
    steps(&mut world, &mut session, 1);
    is(&mut session, "count", 31.0);
    is(&mut session, "starts", 1.0);
    let after = seen(&mut session, "half");
    assert!(after > half && after < half + 0.05, "{half} and {after}");
    // What was said while it waited was not for it.
    is(&mut session, "heard", 0.0);
}

#[test]
fn a_scene_started_over_starts_its_scripts_over() {
    let (mut world, mut session) = yard(r#"Scene.restart("yard");"#);
    steps(&mut world, &mut session, 71);
    assert_eq!(session.scene(), Some("yard"));
    is(&mut session, "count", 1.0);
    is(&mut session, "starts", 2.0);
}

#[test]
fn an_entity_switched_off_by_itself_still_starts_afresh() {
    let (mut world, mut session) = yard(r#"Scene.go("yard");"#);
    steps(&mut world, &mut session, 25);
    is(&mut session, "lamp_starts", 2.0);
    // Off when the scene was left, and still off now it is back.
    steps(&mut world, &mut session, 45 + 19);
    is(&mut session, "lamp_starts", 2.0);
    steps(&mut world, &mut session, 3);
    is(&mut session, "lamp_starts", 3.0);
    assert!(seen(&mut session, "lamp_count") < 4.0);
}
