//! Exercise Bellwater's furniture through the same UI and save store as play.
use lamplighter::project;
use sindri_platform::{InputEvent, Key, MemorySaves};
use sindri_runtime::ProjectRun;

fn frame(run: &mut ProjectRun) {
    let notes = run.step(1.0 / 60.0).unwrap().notes();
    assert!(notes.is_empty(), "{notes:?}");
    run.present().unwrap();
}

fn tap(run: &mut ProjectRun, [x, y]: [f32; 2]) {
    run.input.apply(InputEvent::TouchStarted { id: 1, x, y });
    frame(run);
    run.input.apply(InputEvent::TouchEnded { id: 1 });
    frame(run);
    frame(run);
}

fn button(run: &mut ProjectRun, name: &str) {
    let id = run.entity(name).expect(name);
    let point = run.on_screen(id).expect(name);
    tap(run, point);
}

fn press(run: &mut ProjectRun, key: Key) {
    run.key(key, true);
    frame(run);
    run.key(key, false);
    frame(run);
}

#[test]
fn decorate_by_touch_then_move_cancel_and_remove_after_reload() {
    let size = [390.0, 844.0];
    let mut run = ProjectRun::open(&project(), size).unwrap();
    frame(&mut run);
    frame(&mut run);
    button(&mut run, "build-hammer");
    button(&mut run, "build-next");
    button(&mut run, "build-confirm");
    assert_eq!(run.session.saves().text("home.v1.0", ""), "apple");
    button(&mut run, "build-rotate");
    assert!(run.session.saves().number("home.v1.0.turn", 0.0) > 0.5);
    button(&mut run, "build-move");
    tap(&mut run, [70.0, 500.0]);
    button(&mut run, "build-confirm");
    let x = run.session.saves().number("home.v1.0.x", 0.0);
    assert!(x < -3.0, "moved left via touch to {x}");
    let saved = run.session.saves().to_document();
    let mut run = ProjectRun::open(&project(), size).unwrap();
    run.session
        .keep_saves_in(Box::new(MemorySaves::holding(saved)));
    frame(&mut run);
    frame(&mut run);
    let trees = run.tagged("home-piece");
    assert_eq!(trees.len(), 1);
    assert!((f64::from(run.position(trees[0])[0]) - x).abs() < 0.01);
    assert!(run.world.get(trees[0]).unwrap().transform_3d.unwrap().scale[0] < 0.0);
    button(&mut run, "build-hammer");
    tap(&mut run, [70.0, 500.0]);
    button(&mut run, "build-move");
    button(&mut run, "build-close");
    assert_eq!(run.tagged("home-piece").len(), 1);
    button(&mut run, "build-hammer");
    tap(&mut run, [70.0, 500.0]);
    button(&mut run, "build-remove");
    button(&mut run, "build-confirm");
    assert_eq!(run.session.saves().text("home.v1.0", ""), "");
}

#[test]
fn bank_rejects_building_and_cabin_accepts_furniture() {
    let mut run = ProjectRun::open(&project(), [844.0, 390.0]).unwrap();
    frame(&mut run);
    press(&mut run, Key::B);
    for _ in 0..3 {
        press(&mut run, Key::W);
    }
    press(&mut run, Key::Enter);
    assert_eq!(run.session.saves().text("home.v1.0", ""), "");
    press(&mut run, Key::B);
    for (key, frames) in [(Key::A, 67), (Key::W, 155)] {
        run.key(key, true);
        for _ in 0..frames {
            assert!(run.step(1.0 / 60.0).unwrap().notes().is_empty());
        }
        run.key(key, false);
        frame(&mut run);
    }
    press(&mut run, Key::B);
    press(&mut run, Key::E);
    press(&mut run, Key::Enter);
    assert_eq!(run.session.saves().text("home.v1.0", ""), "chair");
}

#[test]
fn a_full_layout_loads_and_can_still_be_edited() {
    use sindri_core::{SaveStore, SaveValue};
    let mut saved = SaveStore::default();
    for i in 0..48 {
        let prefix = format!("home.v1.{i}");
        saved.set(&prefix, SaveValue::Text("fern".into()));
        saved.set(
            format!("{prefix}.x"),
            SaveValue::Number(f64::from(i % 12 - 6)),
        );
        saved.set(
            format!("{prefix}.y"),
            SaveValue::Number(f64::from(i / 12 - 6)),
        );
    }
    let mut run = ProjectRun::open(&project(), [844.0, 390.0]).unwrap();
    run.session
        .keep_saves_in(Box::new(MemorySaves::holding(saved.to_document())));
    frame(&mut run);
    frame(&mut run);
    assert_eq!(run.tagged("home-piece").len(), 48);
    press(&mut run, Key::B);
    press(&mut run, Key::X);
    press(&mut run, Key::Enter);
    press(&mut run, Key::B);
    assert_eq!(run.tagged("home-piece").len(), 47);
}

#[test]
fn a_tree_blocks_the_walk_but_can_be_removed_from_the_path() {
    let mut run = ProjectRun::open(&project(), [844.0, 390.0]).unwrap();
    frame(&mut run);
    let keeper = run.entity("keeper").unwrap();
    for key in [Key::B, Key::E, Key::Enter, Key::B] {
        press(&mut run, key);
    }
    run.key(Key::D, true);
    for _ in 0..30 {
        assert!(run.step(1.0 / 60.0).unwrap().notes().is_empty());
    }
    run.key(Key::D, false);
    frame(&mut run);
    let x = run.position(keeper)[0];
    assert!((-2.1..-1.8).contains(&x), "stopped at {x}");
    for key in [Key::B, Key::A, Key::X, Key::Enter, Key::B] {
        press(&mut run, key);
    }
    assert!(run.tagged("home-solid").is_empty());
}

#[test]
fn spring_keeps_its_water_when_rotated_and_reloaded() {
    let size = [844.0, 390.0];
    let mut run = ProjectRun::open(&project(), size).unwrap();
    frame(&mut run);
    let natural = run.tagged("brook").len();
    for key in [Key::B, Key::Q, Key::R, Key::Enter, Key::B] {
        press(&mut run, key);
    }
    assert_eq!(run.session.saves().text("home.v1.0", ""), "spring");
    assert_eq!(run.tagged("brook").len(), natural + 2);
    let saved = run.session.saves().to_document();
    let mut run = ProjectRun::open(&project(), size).unwrap();
    run.session
        .keep_saves_in(Box::new(MemorySaves::holding(saved)));
    frame(&mut run);
    frame(&mut run);
    assert_eq!(run.tagged("brook").len(), natural + 2);
    assert!(run.session.saves().number("home.v1.0.turn", 0.0) > 0.5);
    for key in [Key::B, Key::X, Key::Enter, Key::B] {
        press(&mut run, key);
    }
    assert_eq!(run.tagged("brook").len(), natural);
}
