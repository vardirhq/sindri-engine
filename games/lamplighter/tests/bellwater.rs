//! Exercise the actual entry scene, including flight, landing and the bridge.

use lamplighter::project;
use sindri_platform::{InputEvent, Key};
use sindri_runtime::ProjectRun;

fn walk(run: &mut ProjectRun, key: Key, frames: usize) {
    run.key(key, true);
    for frame in 0..=frames {
        if frame == frames {
            run.key(key, false);
        }
        let notes = run.step(1.0 / 60.0).expect("update").notes();
        assert!(notes.is_empty(), "{notes:?}");
    }
    run.present().expect("present valley");
}

#[test]
fn lantern_draws_the_moth_and_crosses_the_brook() {
    let mut run = ProjectRun::open(&project(), [1280.0, 720.0]).expect("open valley");
    let keeper = run.entity("keeper").expect("new lamplighter");
    let moth = run.entity("silkmoth").expect("silkmoth");
    assert!(run.entity("wick").is_none());
    let resting = run.position(moth)[1];
    let bell = run.entity("bell").expect("bell");
    walk(&mut run, Key::W, 50);
    assert!(run.position(keeper)[1] < 0.0, "the bank blocks crossing");
    walk(&mut run, Key::S, 34);
    walk(&mut run, Key::D, 60);
    assert!(run.position(moth)[1] > resting + 0.4);
    let flying = run.world.get(moth).expect("moth");
    assert_eq!(
        flying.components["sindri.animation.sprite"]["playing"],
        "fly"
    );
    walk(&mut run, Key::A, 127);
    assert!(run.position(moth)[1] < resting + 0.1);
    walk(&mut run, Key::W, 100);
    let [x, y] = run.position(keeper);
    assert!(y > 4.2 && x < -7.0, "reached cottage at {x}, {y}");
    let light = &run.world.get(bell).expect("bell").components["sindri.light"];
    assert!(light["intensity"].as_f64().expect("light intensity") > 0.0);
    walk(&mut run, Key::S, 100);
    assert!(run.position(keeper)[1] < -2.0);
}

#[test]
fn turning_changes_the_walk_and_keeps_the_facing_at_rest() {
    let mut run = ProjectRun::open(&project(), [960.0, 540.0]).expect("open valley");
    let keeper = run.entity("keeper").expect("keeper");
    for (key, view, mirrored) in [
        (Key::W, "north", false),
        (Key::A, "side", true),
        (Key::S, "south", false),
        (Key::D, "side", false),
    ] {
        for (down, action) in [(true, "walk"), (false, "idle")] {
            run.key(key, down);
            let notes = run.step(1.0 / 60.0).expect("step").notes();
            assert!(notes.is_empty(), "{notes:?}");
            let data = run.world.get(keeper).expect("keeper");
            assert_eq!(
                data.components["sindri.animation.sprite"]["playing"],
                format!("{action}-{view}")
            );
            assert_eq!(
                data.transform_3d.expect("pose").scale[0].is_sign_negative(),
                mirrored
            );
        }
    }
}

#[test]
fn the_cottage_lights_up_after_sunset_and_goes_dark_after_sunrise() {
    let mut run = ProjectRun::open(&project(), [960.0, 540.0]).expect("open valley");
    let intensity = |run: &ProjectRun, name: &str| {
        let id = run.entity(name).expect("valley light");
        run.world.get(id).expect("light").components["sindri.light"]["intensity"]
            .as_f64()
            .expect("light intensity")
    };
    // Each tap advances three hours. Cross midnight and return to 15:00.
    for hour in [15, 18, 21, 0, 3, 6, 9, 12, 15] {
        let notes = run.step(1.0 / 60.0).expect("clock update").notes();
        assert!(notes.is_empty(), "{notes:?}");
        let sun = intensity(&run, "sun");
        let hearth = intensity(&run, "hearth");
        match hour {
            9..=15 => assert!(sun > 0.4 && hearth < 0.01),
            6 | 18 => assert!(sun > 0.0 && hearth > 0.0),
            _ => assert!(sun < 0.01 && hearth > 4.0),
        }
        walk(&mut run, Key::T, 1);
    }
}

#[test]
fn steer_and_advance_time_with_two_thumbs() {
    fn frame(run: &mut ProjectRun) {
        let notes = run.step(1.0 / 60.0).expect("update").notes();
        assert!(notes.is_empty(), "{notes:?}");
        run.present().expect("present valley");
    }

    for [width, height] in [[390.0, 844.0], [844.0, 390.0]] {
        let mut run = ProjectRun::open(&project(), [width, height]).expect("open valley");
        let keeper = run.entity("keeper").expect("keeper");
        let hearth = run.entity("hearth").expect("hearth");
        frame(&mut run);
        let y = height - 96.0;
        run.input
            .apply(InputEvent::TouchStarted { id: 1, x: 84.0, y });
        frame(&mut run);
        run.input
            .apply(InputEvent::TouchMoved { id: 1, x: 180.0, y });
        frame(&mut run);
        for id in [2, 3] {
            let before = run.position(keeper)[0];
            run.input.apply(InputEvent::TouchStarted {
                id,
                x: width - 66.0,
                y: height - 86.0,
            });
            frame(&mut run);
            run.input.apply(InputEvent::TouchEnded { id });
            frame(&mut run);
            assert!(
                run.position(keeper)[0] > before,
                "steering at width {width}"
            );
        }
        run.input.apply(InputEvent::TouchEnded { id: 1 });
        frame(&mut run);
        let light = &run.world.get(hearth).unwrap().components["sindri.light"];
        assert!(
            light["intensity"].as_f64().unwrap() > 4.0,
            "night at width {width}"
        );
        let [stop_x, stop_y] = run.position(keeper);
        frame(&mut run);
        let [x, y] = run.position(keeper);
        assert!(
            (x - stop_x).abs() < 1e-5 && (y - stop_y).abs() < 1e-5,
            "keeper drifted after release at width {width}"
        );
    }
}

#[test]
fn cabin_bench_lights_the_way_home_at_night() {
    let mut run = ProjectRun::open(&project(), [960.0, 540.0]).expect("open valley");
    let keeper = run.entity("keeper").expect("keeper");
    let lamp = run.entity("waylamp-0").expect("bridge lamp");
    let brightness = |run: &ProjectRun| {
        run.world.get(lamp).unwrap().components["sindri.light"]["intensity"]
            .as_f64()
            .unwrap()
    };
    walk(&mut run, Key::A, 67);
    walk(&mut run, Key::W, 170);
    let [x, y] = run.position(keeper);
    assert!(x > 99.0 && y > 0.0, "inside at {x}, {y}");
    walk(&mut run, Key::T, 1);
    walk(&mut run, Key::T, 1);
    assert!(brightness(&run) < 0.01);
    walk(&mut run, Key::A, 66);
    walk(&mut run, Key::W, 35);
    assert!(brightness(&run) > 2.0);
    // The south wall is solid except for the mat.
    walk(&mut run, Key::S, 105);
    assert!(run.position(keeper)[0] > 90.0);
    walk(&mut run, Key::D, 66);
    walk(&mut run, Key::S, 55);
    let [x, y] = run.position(keeper);
    assert!(
        (x + 9.0).abs() < 0.1 && (0.0..3.0).contains(&y),
        "back on bridge at {x}, {y}"
    );
    assert!(brightness(&run) > 2.0);
    for _ in 0..4 {
        walk(&mut run, Key::T, 1);
    }
    assert!(brightness(&run) < 0.01);
}

#[test]
fn eastern_bridge_reaches_the_star_and_the_moth_tracks_turns() {
    let mut run = ProjectRun::open(&project(), [960.0, 540.0]).expect("open valley");
    let keeper = run.entity("keeper").expect("keeper");
    let moth = run.entity("silkmoth").expect("moth");
    let star = run.entity("willow-star").expect("shrine");
    walk(&mut run, Key::D, 85);
    let before = run.position(moth)[0];
    walk(&mut run, Key::A, 1);
    assert!((run.position(moth)[0] - before).abs() < 0.2);
    walk(&mut run, Key::D, 172);
    walk(&mut run, Key::W, 86);
    let [x, y] = run.position(keeper);
    assert!((x - 20.0).abs() < 0.2 && y > 3.4, "at shrine {x}, {y}");
    walk(&mut run, Key::S, 80);
    assert!(run.position(keeper)[1] < -2.0);
    let light = &run.world.get(star).unwrap().components["sindri.light"];
    assert!(light["intensity"].as_f64().unwrap() > 7.0);
}

#[test]
fn stride_settles_without_sliding_on_release() {
    let mut run = ProjectRun::open(&project(), [960.0, 540.0]).expect("open valley");
    let keeper = run.entity("keeper").expect("keeper");
    let height = |run: &ProjectRun| {
        run.world
            .get(keeper)
            .unwrap()
            .transform_3d
            .unwrap()
            .position[2]
    };
    let rest = height(&run);
    run.key(Key::D, true);
    for _ in 0..7 {
        assert!(run.step(1.0 / 60.0).unwrap().notes().is_empty());
    }
    let x = run.position(keeper)[0];
    let peak = height(&run);
    assert!(peak > rest + 0.02);
    run.key(Key::D, false);
    let mut previous = peak;
    for frame in 0..15 {
        assert!(run.step(1.0 / 60.0).unwrap().notes().is_empty());
        let z = height(&run);
        assert!(z <= previous && z >= rest - 1e-5, "frame {frame}");
        if frame == 0 {
            assert!(
                z > rest + 0.01,
                "the first idle frame should retain some lift"
            );
        }
        assert!((run.position(keeper)[0] - x).abs() < 1e-5);
        previous = z;
    }
    assert!((previous - rest).abs() < 0.001);
}

#[test]
fn shrine_guides_the_keeper_to_the_falls_then_retires_the_trail() {
    let mut run = ProjectRun::open(&project(), [960.0, 540.0]).expect("open valley");
    let lamp = run.entity("route-falls").expect("falls lamp");
    let guide = run.entity("route-falls-spark-0").expect("first guide");
    let intensity = |run: &ProjectRun| {
        run.world.get(lamp).unwrap().components["sindri.light"]["intensity"]
            .as_f64()
            .unwrap()
    };
    let alpha = |run: &ProjectRun| {
        run.world.get(guide).unwrap().components["sindri.sprite"]["tint"][3]
            .as_f64()
            .unwrap()
    };
    walk(&mut run, Key::D, 256);
    assert!(alpha(&run) < 0.01 && intensity(&run) < 0.01);
    walk(&mut run, Key::W, 80);
    walk(&mut run, Key::A, 50);
    assert!(alpha(&run) > 0.4 && intensity(&run) < 0.01);
    walk(&mut run, Key::A, 133);
    walk(&mut run, Key::D, 45);
    assert!(alpha(&run) < 0.01 && intensity(&run) > 5.0);
}
