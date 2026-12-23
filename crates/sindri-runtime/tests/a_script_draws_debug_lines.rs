//! `Debug.line`: what a script draws lasts the step it was drawn in, and a
//! host has it to draw.

use serde_json::json;
use sindri_core::{EntityData, SceneComponent, World};
use sindri_decay::{ScriptComponent, ScriptSources};
use sindri_platform::InputState;
use sindri_runtime::Session;
use sindri_scene::{SceneExtractor, WorldLine};

const THINKER: &str = r"
script Thinker {
    var drawn: bool = false;
    fn update(dt: f32) {
        if (this.drawn) { return; }
        this.drawn = true;
        Debug.line(Vec2(1.0, 2.0), Vec2(3.0, 4.0), Color(1.0, 0.5, 0.0, 1.0));
        Debug.line3d(Vec3(0.0, 0.0, 0.0), Vec3(0.0, 0.0, 5.0), Color(0.0, 1.0, 0.0, 1.0));
        Debug.circle(Vec2(10.0, 0.0), 2.0, Color(0.0, 0.0, 1.0, 1.0));
    }
}
";

#[test]
fn lines_last_the_step_they_are_drawn_in() {
    let mut scene = SceneExtractor::new().expect("the engine's components register");
    scene
        .register::<ScriptComponent>("Script")
        .expect("sindri.script registers");
    let mut sources = ScriptSources::new();
    sources.insert("scripts/thinker.decay", THINKER);
    let mut session = Session::with_sources(scene.components().clone(), sources);
    let mut world = World::default();
    world.spawn(EntityData {
        components: [(
            ScriptComponent::TYPE_NAME.to_owned(),
            json!({ "source": "scripts/thinker.decay", "script": "Thinker" }),
        )]
        .into_iter()
        .collect(),
        ..EntityData::default()
    });
    let mut step = || -> Vec<WorldLine> {
        let report = session
            .step(
                &mut world,
                &InputState::default(),
                (640.0, 360.0),
                1.0 / 60.0,
            )
            .expect("steps");
        assert!(report.scripts.failures.is_empty(), "{:?}", report.scripts);
        session.scripts().blackboard().lines().to_vec()
    };

    let lines = step();
    assert_eq!(
        lines[0],
        WorldLine {
            from: [1.0, 2.0, 0.0],
            to: [3.0, 4.0, 0.0],
            color: [1.0, 0.5, 0.0, 1.0],
        }
    );
    let ahead = WorldLine {
        from: [0.0; 3],
        to: [0.0, 0.0, 5.0],
        color: [0.0, 1.0, 0.0, 1.0],
    };
    assert_eq!(lines[1], ahead);
    let circle = &lines[2..];
    assert_eq!(circle.len(), 32);
    for line in circle {
        assert!(((line.from[0] - 10.0).hypot(line.from[1]) - 2.0).abs() < 1.0e-4);
    }
    assert_eq!(step(), [], "they are wiped as the next step begins");
}
