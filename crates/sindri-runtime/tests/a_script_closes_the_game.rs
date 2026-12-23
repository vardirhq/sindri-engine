//! A menu's Quit button: a script asks to close the game, and the host that
//! can do it is told once. A host that cannot says so first.

use serde_json::json;
use sindri_core::{EntityData, SceneComponent, World};
use sindri_decay::{ScriptComponent, ScriptSources};
use sindri_platform::InputState;
use sindri_runtime::Session;
use sindri_scene::SceneExtractor;

const MENU: &str = r"
script Menu {
    fn start() {
        print(Game.can_quit);
        Game.quit();
    }
}
";

/// What the script read as it started, and whether each of two hosts' frames
/// was asked to close.
fn play(can: bool) -> (Vec<String>, [bool; 2]) {
    let mut scene = SceneExtractor::new().expect("the engine's components register");
    scene
        .register::<ScriptComponent>("Script")
        .expect("sindri.script registers");
    let mut sources = ScriptSources::new();
    sources.insert("scripts/menu.decay", MENU);
    let mut session = Session::with_sources(scene.components().clone(), sources);
    let mut world = World::default();
    world.spawn(EntityData {
        components: [(
            ScriptComponent::TYPE_NAME.to_owned(),
            json!({ "source": "scripts/menu.decay", "script": "Menu" }),
        )]
        .into_iter()
        .collect(),
        ..EntityData::default()
    });
    assert!(!session.take_quit(can), "nobody has asked yet");
    let input = InputState::default();
    let mut printed = Vec::new();
    let asked = [(); 2].map(|()| {
        let report = session
            .step(&mut world, &input, (640.0, 360.0), 1.0 / 60.0)
            .expect("steps");
        assert!(report.scripts.failures.is_empty(), "{:?}", report.scripts);
        printed.extend(report.scripts.printed.into_iter().map(|line| line.message));
        session.take_quit(can)
    });
    (printed, asked)
}

#[test]
fn a_window_closes_when_a_script_quits() {
    assert_eq!(play(true), (vec!["true".to_owned()], [true, false]));
}

#[test]
fn a_page_that_cannot_close_says_so_and_carries_on() {
    assert_eq!(play(false), (vec!["false".to_owned()], [false, false]));
}
