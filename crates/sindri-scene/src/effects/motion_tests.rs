//! What carries a fleck, what stops it, and what it looks like on the way.

use std::time::Duration;

use sindri_core::EntityId;

use super::super::{Effects2d, Fleck, FrameOrder, Landing, ParticlesComponent, Surface};
use super::Air;

const STEP: Duration = Duration::from_micros(16_667);

/// Dropped from a height, all alike.
fn dropped(landing: Landing) -> ParticlesComponent {
    ParticlesComponent {
        texture: "chip.png".to_owned(),
        speed: 0.0,
        lifetime: 5.0,
        lifetime_spread: 0.0,
        gravity: [0.0, -10.0],
        size: 0.2,
        size_end: 0.2,
        landing,
        bounce: 0.5,
        ..ParticlesComponent::default()
    }
}

fn thrown(particles: &ParticlesComponent, at: [f32; 2], count: u32) -> Effects2d {
    let mut effects = Effects2d::default();
    effects.emit_now(EntityId::from_bits(1), particles, at, count);
    effects
}

/// Flat ground at a height of zero, on the first layer.
fn floor(from: [f32; 2], to: [f32; 2], mask: u32) -> Option<Surface> {
    (mask & 1 == 1 && from[1] >= 0.0 && to[1] < 0.0).then(|| Surface {
        point: [
            (to[0] - from[0]).mul_add(from[1] / (from[1] - to[1]), from[0]),
            0.0,
        ],
        normal: [0.0, 1.0],
    })
}

fn run(effects: &mut Effects2d, steps: usize) {
    for _ in 0..steps {
        effects.advance_over(STEP, floor);
    }
}

fn only(effects: &Effects2d) -> Fleck {
    assert_eq!(effects.live(), 1);
    effects.flecks()[0]
}

#[test]
fn one_that_settles_lies_on_the_ground_until_its_life_is_over() {
    let mut effects = thrown(&dropped(Landing::Settle), [1.0, 2.0], 1);
    run(&mut effects, 120);
    let lying = only(&effects);
    assert!(lying.resting);
    // On its edge rather than half sunk in.
    assert!((lying.position[1] - 0.1).abs() < 1.0e-4, "{lying:?}");
    run(&mut effects, 60);
    assert_eq!(
        only(&effects).position.map(f32::to_bits),
        lying.position.map(f32::to_bits)
    );
    run(&mut effects, 150);
    assert_eq!(effects.live(), 0);
}

#[test]
fn one_that_bounces_comes_up_lower_each_time_and_then_lies_still() {
    let mut effects = thrown(&dropped(Landing::Bounce), [0.0, 2.0], 1);
    let mut tops = Vec::new();
    let mut rising = false;
    for _ in 0..280 {
        run(&mut effects, 1);
        let fleck = only(&effects);
        assert!(fleck.position[1] > 0.0, "it went through: {fleck:?}");
        let up = fleck.velocity[1] > 0.0;
        if rising && !up {
            tops.push(fleck.position[1]);
        }
        rising = up;
    }
    assert!(tops.len() >= 2, "{tops:?}");
    assert!(tops.windows(2).all(|pair| pair[1] < pair[0]), "{tops:?}");
    assert!(only(&effects).resting);
}

#[test]
fn one_that_vanishes_is_gone_where_it_lands_and_makes_room_for_another() {
    let mut effects = thrown(&dropped(Landing::Vanish), [0.0, 0.5], 1);
    run(&mut effects, 60);
    assert_eq!(effects.live(), 0);
    assert_eq!(effects.emitter_live(EntityId::from_bits(1)), 0);
}

#[test]
fn one_that_does_not_land_never_asks_what_is_there() {
    let mut effects = thrown(&dropped(Landing::Through), [0.0, 0.5], 1);
    for _ in 0..60 {
        effects.advance_over(STEP, |_, _, _| panic!("asked about the ground"));
    }
    assert!(only(&effects).position[1] < -1.0);
}

#[test]
fn it_lands_only_on_the_layers_it_was_told_of() {
    let second = ParticlesComponent {
        land_on: 2,
        ..dropped(Landing::Settle)
    };
    let mut effects = thrown(&second, [0.0, 0.5], 1);
    run(&mut effects, 60);
    assert!(only(&effects).position[1] < -1.0);
}

/// Kicked up from the ground itself, where a foot is.
#[test]
fn one_thrown_from_the_ground_is_neither_caught_nor_pushed_up() {
    let kicked = ParticlesComponent {
        speed: 3.0,
        speed_spread: 0.0,
        spread: 0.0,
        ..dropped(Landing::Settle)
    };
    let mut effects = thrown(&kicked, [0.0, 0.02], 1);
    run(&mut effects, 5);
    assert!(only(&effects).position[1] > 0.15);

    let mut dropped = thrown(&dropped(Landing::Settle), [0.0, 0.02], 1);
    run(&mut dropped, 5);
    let lying = only(&dropped);
    assert!(lying.resting && lying.position[1] <= 0.02, "{lying:?}");
}

#[test]
fn the_wind_carries_them_however_much_drag_there_is() {
    let blown = ParticlesComponent {
        speed: 0.0,
        drag: 5.0,
        lifetime: 5.0,
        wind: [2.0, 0.0],
        ..ParticlesComponent::default()
    };
    let mut effects = thrown(&blown, [0.0, 0.0], 1);
    run(&mut effects, 60);
    let at = only(&effects).position;
    assert!((at[0] - 2.0).abs() < 0.01 && at[1].abs() < 1.0e-6, "{at:?}");
}

#[test]
fn swirling_air_carries_neighbours_alike_and_strangers_apart() {
    let swirled = ParticlesComponent {
        speed: 0.0,
        lifetime: 5.0,
        turbulence: 1.0,
        ..ParticlesComponent::default()
    };
    let after = |at: [f32; 2]| {
        let mut effects = thrown(&swirled, at, 1);
        run(&mut effects, 20);
        let now = only(&effects).position;
        [now[0] - at[0], now[1] - at[1]]
    };
    let here = after([0.0, 0.0]);
    let near = after([0.05, 0.0]);
    let far = after([3.0, 1.0]);
    let apart = |a: [f32; 2], b: [f32; 2]| (a[0] - b[0]).hypot(a[1] - b[1]);
    assert!(here[0].hypot(here[1]) > 0.05, "it stood still");
    assert!(apart(here, near) < apart(here, far) / 3.0);
}

/// `turbulence` is documented as a speed, so the air has to go about that fast.
#[test]
fn the_air_swirls_at_about_the_speed_asked_for() {
    let mut air = Air::default();
    let (mut sum, mut most) = (0.0, 0.0_f32);
    for step in 0..4_000_u16 {
        air.advance(STEP);
        let way = f32::from(step);
        let [x, y] = air.swirl([way * 0.37, way * -0.23], 2.0, 0.2);
        sum += x.mul_add(x, y * y);
        most = most.max(x.hypot(y));
    }
    let typical = (sum / 4_000.0).sqrt();
    assert!((0.9..1.1).contains(&typical), "{typical}");
    assert!(most < 3.5, "{most}");
}

#[test]
fn a_trail_grows_with_the_fleck_and_never_past_where_it_began() {
    let streak = ParticlesComponent {
        speed: 6.0,
        speed_spread: 0.0,
        lifetime: 5.0,
        trail: 0.1,
        ..ParticlesComponent::default()
    };
    let mut effects = thrown(&streak, [0.0, 0.0], 1);
    let trail = |effects: &Effects2d| effects.trail_of(&only(effects));
    assert!(trail(&effects).abs() < 1.0e-6);
    run(&mut effects, 2);
    assert!((trail(&effects) - 0.2).abs() < 1.0e-3);
    run(&mut effects, 30);
    assert!((trail(&effects) - 0.6).abs() < 1.0e-3);
}

fn pictures(order: FrameOrder) -> ParticlesComponent {
    ParticlesComponent {
        texture: "puff.png#a".to_owned(),
        frames: ["a", "b", "c", "d"].map(str::to_owned).to_vec(),
        frame_order: order,
        lifetime: 1.0,
        lifetime_spread: 0.0,
        ..ParticlesComponent::default()
    }
}

#[test]
fn frames_go_by_once_over_a_life() {
    let mut effects = thrown(&pictures(FrameOrder::Life), [0.0, 0.0], 1);
    let mut seen = Vec::new();
    for _ in 0..58 {
        let shown = effects
            .texture(effects.texture_of(&only(&effects)))
            .unwrap()
            .to_owned();
        if seen.last() != Some(&shown) {
            seen.push(shown);
        }
        run(&mut effects, 1);
    }
    assert_eq!(
        seen,
        ["puff.png#a", "puff.png#b", "puff.png#c", "puff.png#d"]
    );
}

#[test]
fn a_random_frame_is_kept_for_life_and_differs_from_one_to_the_next() {
    let mut effects = thrown(&pictures(FrameOrder::Random), [0.0, 0.0], 40);
    let shown = |effects: &Effects2d| {
        effects
            .flecks()
            .iter()
            .map(|fleck| effects.texture_of(fleck))
            .collect::<Vec<_>>()
    };
    let first = shown(&effects);
    let kinds: std::collections::BTreeSet<_> = first.iter().collect();
    assert_eq!(kinds.len(), 4);
    run(&mut effects, 40);
    assert_eq!(shown(&effects), first);
}

#[test]
fn size_spread_varies_both_sizes_together() {
    let uneven = ParticlesComponent {
        size: 1.0,
        size_end: 2.0,
        size_spread: 0.5,
        ..ParticlesComponent::default()
    };
    let effects = thrown(&uneven, [0.0, 0.0], 50);
    let sizes: Vec<f32> = effects.flecks().iter().map(|fleck| fleck.size).collect();
    assert!(sizes.iter().all(|size| (0.5..=1.5).contains(size)));
    assert!(sizes.iter().any(|size| *size < 0.7) && sizes.iter().any(|size| *size > 1.3));
    for fleck in effects.flecks() {
        assert!((fleck.size_end - fleck.size * 2.0).abs() < 1.0e-5);
    }
}

/// An emitter from before there was any of this throws what it always threw.
#[test]
fn an_emitter_that_asks_for_none_of_it_draws_the_same_numbers() {
    let plain = ParticlesComponent {
        random_rotation: true,
        ..ParticlesComponent::default()
    };
    let blown = ParticlesComponent {
        wind: [1.0, 0.0],
        trail: 0.1,
        landing: Landing::Settle,
        ..plain.clone()
    };
    let starts = |particles| {
        thrown(particles, [0.0, 0.0], 20)
            .flecks()
            .iter()
            .map(|fleck| (fleck.velocity.map(f32::to_bits), fleck.rotation.to_bits()))
            .collect::<Vec<_>>()
    };
    assert_eq!(starts(&plain), starts(&blown));
}
