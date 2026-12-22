//! The Model Animation Lab, played with ordinary keys to its goal.
use std::path::Path;

use sindri_core::EntityId;
use sindri_platform::{InputEvent, Key};
use sindri_runtime::{ProjectRun, STEP};

fn open() -> ProjectRun {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/model-animation");
    ProjectRun::open(&path, [960.0, 540.0]).expect("the project opens")
}

fn steps(run: &mut ProjectRun, count: usize) -> Vec<String> {
    let mut said = Vec::new();
    for _ in 0..count {
        let report = run.step(STEP).expect("the project steps");
        assert!(report.notes().is_empty(), "{report:?}");
        said.extend(report.scripts.printed.into_iter().map(|line| line.message));
    }
    said
}

fn clip(run: &ProjectRun, entity: EntityId) -> String {
    let data = run.world.get(entity).unwrap();
    let playing = &data.components["sindri.animation.model"]["playing"];
    playing.as_str().unwrap().to_owned()
}

#[test]
fn the_hiker_moves_as_it_is_animated_and_the_friend_waves_back() {
    let mut run = open();
    let hiker = run.entity("hiker").unwrap();
    let body = run.entity("hiker-body").unwrap();
    let friend = run.entity("friend").unwrap();
    steps(&mut run, 20);
    assert_eq!(clip(&run, body), "idle");

    run.input.apply(InputEvent::KeyPressed(Key::D));
    steps(&mut run, 20);
    assert_eq!(clip(&run, body), "walk");
    run.input.apply(InputEvent::KeyPressed(Key::ShiftLeft));
    steps(&mut run, 2);
    assert_eq!(clip(&run, body), "run");

    // A run into the log needs a jump, and landing goes back to running.
    let mut said = Vec::new();
    while run.world.world_transform(hiker).unwrap().position[0] < 2.2 {
        said.extend(steps(&mut run, 1));
    }
    run.input.apply(InputEvent::KeyPressed(Key::Space));
    said.extend(steps(&mut run, 6));
    run.input.apply(InputEvent::KeyReleased(Key::Space));
    assert_eq!(clip(&run, body), "jump");
    said.extend(steps(&mut run, 50));
    assert_eq!(clip(&run, body), "run");
    let place = run.world.world_transform(hiker).unwrap().position;
    assert!(place[0] > 4.0, "over the log: {place:?}");

    while clip(&run, friend) != "wave" {
        said.extend(steps(&mut run, 1));
        assert!(said.len() < 50, "the friend waves");
        let place = run.world.world_transform(hiker).unwrap().position;
        assert!(place[0] < 7.0, "the friend waves before the hiker is past");
    }
    run.input.apply(InputEvent::KeyReleased(Key::D));
    run.input.apply(InputEvent::KeyReleased(Key::ShiftLeft));
    said.extend(steps(&mut run, 100));
    assert!(!said.iter().any(|line| line == "Friend has waved"));
    said.extend(steps(&mut run, 40));
    assert_eq!(said, ["Hiker jumped", "Friend waves", "Friend has waved"]);
    assert_eq!(clip(&run, body), "idle");
    assert_eq!(clip(&run, friend), "idle");
}
