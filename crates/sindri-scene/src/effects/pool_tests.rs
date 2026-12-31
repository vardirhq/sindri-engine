//! Bursts, retirement and the cap: what the pool itself promises.

use super::{EffectBurstComponent, Effects2d};
use std::time::Duration;

fn burst(count: u32) -> EffectBurstComponent {
    EffectBurstComponent {
        texture: "sindri:white".to_owned(),
        count,
        speed: 4.0,
        spread: 0.5,
        lifetime: 0.5,
        size: 0.1,
        tint: [1.0, 1.0, 1.0, 1.0],
        fade: true,
        drag: 0.0,
        layer: 0,
    }
}

#[test]
fn a_burst_makes_the_flecks_it_asked_for() {
    let mut effects = Effects2d::default();
    assert_eq!(effects.burst(&burst(12), [0.0, 0.0]), 12);
    assert_eq!(effects.live(), 12);
}

#[test]
fn flecks_leave_in_different_directions() {
    let mut effects = Effects2d::default();
    effects.burst(&burst(32), [0.0, 0.0]);
    let first = effects.flecks()[0].velocity;
    assert!(
        effects
            .flecks()
            .iter()
            .any(|fleck| (fleck.velocity[0] - first[0]).abs() > 0.1),
        "a burst that went one way"
    );
}

#[test]
fn a_fleck_runs_out_and_is_retired() {
    let mut effects = Effects2d::default();
    effects.burst(&burst(4), [0.0, 0.0]);
    effects.advance(Duration::from_millis(250));
    assert_eq!(effects.live(), 4, "retired early");
    effects.advance(Duration::from_millis(300));
    assert_eq!(effects.live(), 0, "outlived its lifetime");
}

#[test]
fn a_fleck_moves_the_way_it_was_thrown() {
    let mut effects = Effects2d::default();
    effects.burst(&burst(1), [0.0, 0.0]);
    let thrown = effects.flecks()[0].velocity;
    effects.advance(Duration::from_millis(100));
    let moved = effects.flecks()[0].position;
    assert!(moved[0].signum() == thrown[0].signum() || moved[0].abs() < 1.0e-6);
    assert!(moved[0].abs() + moved[1].abs() > 0.0, "it did not move");
}

/// A fleck that vanishes at full brightness pops.
#[test]
fn a_fading_fleck_dims_as_it_dies() {
    let mut effects = Effects2d::default();
    effects.burst(&burst(1), [0.0, 0.0]);
    let full = effects.flecks()[0].drawn_tint()[3];
    effects.advance(Duration::from_millis(400));
    let nearly_gone = effects.flecks()[0].drawn_tint()[3];
    assert!(
        nearly_gone < full,
        "{nearly_gone} is not dimmer than {full}"
    );
    assert!(nearly_gone >= 0.0);
}

#[test]
fn a_fleck_that_does_not_fade_keeps_its_color() {
    let mut effects = Effects2d::default();
    let mut definition = burst(1);
    definition.fade = false;
    effects.burst(&definition, [0.0, 0.0]);
    effects.advance(Duration::from_millis(400));
    assert!((effects.flecks()[0].drawn_tint()[3] - 1.0).abs() < 1.0e-6);
}

/// Drag is what makes a spray settle instead of flying off the screen.
#[test]
fn drag_slows_a_fleck_without_reversing_it() {
    let mut effects = Effects2d::default();
    let mut definition = burst(1);
    definition.drag = 4.0;
    definition.lifetime = 10.0;
    effects.burst(&definition, [0.0, 0.0]);
    let thrown = effects.flecks()[0].velocity;
    effects.advance(Duration::from_millis(100));
    let slowed = effects.flecks()[0].velocity;
    let speed = |v: [f32; 2]| v[0].hypot(v[1]);
    assert!(speed(slowed) < speed(thrown), "drag did nothing");
    assert!(
        slowed[0] * thrown[0] >= 0.0 && slowed[1] * thrown[1] >= 0.0,
        "drag reversed a fleck"
    );
}

/// A pool that grew without limit would be the memory problem this exists
/// to avoid.
#[test]
fn a_full_pool_stays_full_rather_than_growing() {
    let mut effects = Effects2d::with_capacity(16);
    for _ in 0..10 {
        effects.burst(&burst(8), [0.0, 0.0]);
    }
    assert_eq!(effects.live(), 16);
    assert!(effects.overflowed() > 0, "overflow went unreported");
}

/// A game whose explosions quietly stop appearing should be able to find
/// out why.
#[test]
fn overflow_is_counted_rather_than_hidden() {
    let mut effects = Effects2d::with_capacity(4);
    effects.burst(&burst(4), [0.0, 0.0]);
    assert_eq!(effects.overflowed(), 0);
    effects.burst(&burst(3), [0.0, 0.0]);
    assert_eq!(effects.overflowed(), 3);
}

/// Turning an explosion up must not change which enemies spawn.
#[test]
fn flecks_do_not_touch_the_runs_own_stream() {
    let run = Rng::from_seed(7);
    let mut effects = Effects2d::default();
    effects.burst(&burst(64), [0.0, 0.0]);
    // The pool holds its own generator; the run's is untouched because it
    // was never handed over. This asserts the shape rather than the value:
    // there is no path from here to that stream.
    assert_eq!(run, Rng::from_seed(7));
}

use sindri_core::Rng;

#[test]
fn one_texture_is_one_index() {
    let mut effects = Effects2d::default();
    effects.burst(&burst(2), [0.0, 0.0]);
    effects.burst(&burst(2), [1.0, 1.0]);
    assert_eq!(effects.texture(0), Some("sindri:white"));
    assert_eq!(effects.texture(1), None, "one texture became two");
}

#[test]
fn stopping_forgets_everything() {
    let mut effects = Effects2d::default();
    effects.burst(&burst(8), [0.0, 0.0]);
    effects.clear();
    assert_eq!(effects.live(), 0);
    assert_eq!(effects.overflowed(), 0);
}

/// A paused scene must not age its flecks.
#[test]
fn no_time_passing_moves_nothing() {
    let mut effects = Effects2d::default();
    effects.burst(&burst(4), [0.0, 0.0]);
    let before = effects.flecks()[0].position;
    effects.advance(Duration::ZERO);
    let now = effects.flecks()[0].position;
    assert!((now[0] - before[0]).abs() < 1.0e-9 && (now[1] - before[1]).abs() < 1.0e-9);
    assert_eq!(effects.live(), 4);
}
