//! How a fleck moves: thrown, carried on the air, and landing on something.
//!
//! A fleck keeps the speed it was thrown with, which gravity and drag change.
//! The air is a second movement added on top: a steady wind, and swirls in it.
//! It is a place in the world rather than a push on each fleck, so two that are
//! near each other are carried the same way and a cloud rolls instead of
//! scattering.

use std::time::Duration;

use super::Fleck;
use super::particles::{FrameOrder, Landing, ParticlesComponent};

/// Below this speed away from the ground, in world units a second, a bouncing
/// fleck is done bouncing.
const STILL: f32 = 0.35;

/// How much a surface has to face up for a bouncing fleck to lie on it.
const FLAT: f32 = 0.5;

/// Where a fleck met something solid, and which way that faces.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Surface {
    pub point: [f32; 2],
    /// A unit vector out of the surface.
    pub normal: [f32; 2],
}

/// What the flecks of one emitter have in common, kept once rather than in
/// every one of them.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Manner {
    /// Indices of its pictures in the pool's list, when it has several.
    pub(super) pictures: Vec<usize>,
    order: FrameOrder,
    wind: [f32; 2],
    turbulence: f32,
    turbulence_scale: f32,
    turbulence_speed: f32,
    landing: Landing,
    bounce: f32,
    land_on: u32,
    trail: f32,
}

impl Manner {
    /// What `particles` asks for beyond being thrown, or nothing when it asks
    /// for nothing: most emitters, whose flecks then skip all of this.
    pub(super) fn of(particles: &ParticlesComponent, pictures: Vec<usize>) -> Option<Self> {
        let plain = pictures.is_empty()
            && particles.wind == [0.0, 0.0]
            && particles.turbulence <= 0.0
            && particles.landing == Landing::Through
            && particles.trail <= 0.0;
        (!plain).then_some(Self {
            pictures,
            order: particles.frame_order,
            wind: particles.wind,
            turbulence: particles.turbulence,
            turbulence_scale: particles.turbulence_scale,
            turbulence_speed: particles.turbulence_speed,
            landing: particles.landing,
            bounce: particles.bounce,
            land_on: particles.land_on,
            trail: particles.trail,
        })
    }

    /// The picture a fleck shows now, when this has several.
    pub(super) fn picture(&self, fleck: &Fleck) -> Option<usize> {
        let last = self.pictures.len().checked_sub(1)?;
        let at = match self.order {
            FrameOrder::Random => fleck.frame,
            #[allow(
                clippy::cast_possible_truncation,
                clippy::cast_precision_loss,
                clippy::cast_sign_loss
            )]
            FrameOrder::Life => (fleck.through() * self.pictures.len() as f32) as usize,
        };
        self.pictures.get(at.min(last)).copied()
    }

    /// How far behind a fleck its trail reaches: as far as it goes in `trail`
    /// seconds, and never further than it has come.
    pub(super) fn trail(&self, fleck: &Fleck) -> f32 {
        fleck.moving[0].hypot(fleck.moving[1]) * self.trail.min(fleck.age())
    }

    fn air(&self, air: &Air, at: [f32; 2]) -> [f32; 2] {
        if self.turbulence <= 0.0 {
            return self.wind;
        }
        let swirl = air.swirl(at, self.turbulence_scale, self.turbulence_speed);
        [
            swirl[0].mul_add(self.turbulence, self.wind[0]),
            swirl[1].mul_add(self.turbulence, self.wind[1]),
        ]
    }

    /// What stops `fleck` in the next `seconds`, and where it is held.
    fn meets(
        &self,
        fleck: &Fleck,
        seconds: f32,
        ground: &impl Fn([f32; 2], [f32; 2], u32) -> Option<Surface>,
    ) -> Option<([f32; 2], [f32; 2])> {
        let speed = fleck.moving[0].hypot(fleck.moving[1]);
        if self.landing == Landing::Through || speed <= 0.0 {
            return None;
        }
        // Its edge meets the ground before its middle does.
        let radius = fleck.drawn_size() / 2.0;
        let reach = (speed * seconds + radius) / speed;
        let from = fleck.position;
        let to = [
            fleck.moving[0].mul_add(reach, from[0]),
            fleck.moving[1].mul_add(reach, from[1]),
        ];
        let Surface { point, normal } = ground(from, to, self.land_on)?;
        let into = fleck.moving[0].mul_add(normal[0], fleck.moving[1] * normal[1]);
        // Something it is inside of has no side to land on.
        if into >= 0.0 {
            return None;
        }
        // One thrown from closer than its own edge is not pushed back out.
        let apart = (from[0] - point[0]).mul_add(normal[0], (from[1] - point[1]) * normal[1]);
        let held = radius.min(apart.max(0.0));
        let at = [
            normal[0].mul_add(held, point[0]),
            normal[1].mul_add(held, point[1]),
        ];
        Some((at, normal))
    }
}

impl Fleck {
    /// Moves it on by `seconds`. False once it is over.
    pub(super) fn goes_on(
        &mut self,
        manner: Option<&Manner>,
        air: &Air,
        seconds: f32,
        ground: &impl Fn([f32; 2], [f32; 2], u32) -> Option<Surface>,
    ) -> bool {
        self.remaining -= seconds;
        if self.remaining <= 0.0 {
            return false;
        }
        if self.resting {
            return true;
        }
        self.velocity[0] += self.gravity[0] * seconds;
        self.velocity[1] += self.gravity[1] * seconds;
        self.rotation += self.spin * seconds;
        self.moving = self.velocity;
        if let Some(manner) = manner {
            let carried = manner.air(air, self.position);
            self.moving[0] += carried[0];
            self.moving[1] += carried[1];
            if let Some((at, normal)) = manner.meets(self, seconds, ground) {
                self.position = at;
                return self.lands(manner, normal);
            }
        }
        self.position[0] += self.moving[0] * seconds;
        self.position[1] += self.moving[1] * seconds;
        // Exponential rather than linear, so drag is a rate a designer can
        // reason about and a fleck never reverses.
        let kept = (1.0 - self.drag * seconds).clamp(0.0, 1.0);
        self.velocity[0] *= kept;
        self.velocity[1] *= kept;
        true
    }

    /// What becomes of it on a surface facing `normal`. False if that is the
    /// end of it.
    fn lands(&mut self, manner: &Manner, normal: [f32; 2]) -> bool {
        match manner.landing {
            Landing::Through => {}
            Landing::Vanish => return false,
            Landing::Settle => self.rest(),
            Landing::Bounce => {
                let into = self.velocity[0].mul_add(normal[0], self.velocity[1] * normal[1]);
                let away = (-into * manner.bounce).max(0.0);
                // Along the surface it loses less than it does off it.
                let kept = f32::midpoint(1.0, manner.bounce);
                for (speed, normal) in self.velocity.iter_mut().zip(normal) {
                    let along = into.mul_add(-normal, *speed);
                    *speed = along.mul_add(kept, normal * away);
                }
                self.moving = self.velocity;
                if away < STILL && normal[1] > FLAT {
                    self.rest();
                }
            }
        }
        true
    }

    fn rest(&mut self) {
        self.velocity = [0.0, 0.0];
        self.moving = [0.0, 0.0];
        self.resting = true;
    }
}

/// The swirls in the air: the same everywhere in one pool, so what drifts near
/// something else drifts with it.
#[derive(Clone, Debug, Default)]
pub(super) struct Air {
    seconds: f64,
}

/// One of the waves the swirls are made of: the way it runs, how many times
/// finer than the widest it is, how strong, how fast it changes and where it
/// starts.
struct Wave {
    way: [f32; 2],
    finer: f32,
    strength: f32,
    pace: f64,
    start: f64,
}

/// Each pushes across the way it runs, so together they turn round and round
/// and never pile flecks up in one spot: such a flow has nowhere it runs into.
/// Five at odd angles and odd sizes, so no repeat is seen.
const WAVES: [Wave; 5] = [
    Wave {
        way: [0.956_305, 0.292_372],
        finer: 1.0,
        strength: 1.0,
        pace: 0.9,
        start: 0.0,
    },
    Wave {
        way: [-0.190_809, 0.981_627],
        finer: 1.3,
        strength: 1.0,
        pace: -1.1,
        start: 1.7,
    },
    Wave {
        way: [-0.838_671, 0.544_639],
        finer: 0.8,
        strength: 1.0,
        pace: 0.7,
        start: 4.1,
    },
    Wave {
        way: [0.453_991, 0.891_007],
        finer: 2.1,
        strength: 0.6,
        pace: 1.6,
        start: 2.6,
    },
    Wave {
        way: [-0.669_131, 0.743_145],
        finer: 2.9,
        strength: 0.45,
        pace: -1.9,
        start: 5.3,
    },
];

/// Brings the waves together to a typical speed of one.
const EVENED: f32 = 0.749;

impl Air {
    pub(super) fn advance(&mut self, delta: Duration) {
        self.seconds += delta.as_secs_f64();
    }

    /// Which way the air goes at a place, about one unit a second at its usual.
    /// A swirl is `scale` world units across, and the whole changes `speed`
    /// times a second.
    fn swirl(&self, at: [f32; 2], scale: f32, speed: f32) -> [f32; 2] {
        use std::f64::consts::TAU;
        let mut going = [0.0, 0.0];
        for wave in &WAVES {
            // Half a wave is one swirl.
            let along = f64::from(at[0].mul_add(wave.way[0], at[1] * wave.way[1]))
                * f64::from(wave.finer)
                / f64::from(scale * 2.0);
            let turns = (self.seconds * f64::from(speed)).mul_add(wave.pace, along);
            #[allow(clippy::cast_possible_truncation)]
            let push = (turns.fract() * TAU + wave.start).cos() as f32 * wave.strength * EVENED;
            going[0] -= wave.way[1] * push;
            going[1] += wave.way[0] * push;
        }
        going
    }
}

#[cfg(test)]
#[path = "motion_tests.rs"]
mod tests;
