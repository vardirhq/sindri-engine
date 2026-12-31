//! `sindri.particles`: an emitter that keeps throwing flecks while it plays.
//!
//! A burst is one throw a script makes. An emitter is a stream the scene
//! authors: sparkle round a coin, dust at a runner's feet, smoke from a
//! chimney. Its particles are flecks in the same pool, so a thousand of them
//! cost what a thousand flecks cost, and they come from the pool's own random
//! stream, so a seeded run stays the same run however many there are.

use serde::{Deserialize, Serialize};
use sindri_core::SceneComponent;

/// Where in the emitter's shape a particle starts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EmissionShape {
    /// The emitter's own position.
    #[default]
    Point,
    /// Anywhere inside a circle `shape_size[0]` across.
    Circle,
    /// Anywhere inside a `shape_size` rectangle.
    Box,
    /// On the edge of a circle `shape_size[0]` across.
    Ring,
}

impl EmissionShape {
    pub const NAMES: [&'static str; 4] = ["point", "circle", "box", "ring"];
}

/// Whether particles follow their emitter once they are out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ParticleSpace {
    /// They stay where they were thrown: a trail.
    #[default]
    World,
    /// They move with the emitter: a halo.
    Local,
}

impl ParticleSpace {
    pub const NAMES: [&'static str; 2] = ["world", "local"];
}

/// How particles go together with what is behind them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ParticleBlend {
    /// Drawn over it: snow, smoke, dust.
    #[default]
    Over,
    /// Added to it, as light is: fire, sparks, magic. Where many overlap it is
    /// brighter. They give their own light, whatever `glow` says.
    Add,
}

impl ParticleBlend {
    pub const NAMES: [&'static str; 2] = ["over", "add"];
}

/// Which of an emitter's `frames` a particle shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FrameOrder {
    /// All of them, once, over its life: a puff that swirls and falls apart.
    #[default]
    Life,
    /// One of them, picked as it is thrown and kept: flakes that differ.
    Random,
}

impl FrameOrder {
    pub const NAMES: [&'static str; 2] = ["life", "random"];
}

/// What a particle does when it meets something solid.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Landing {
    /// Nothing: it goes through, and costs nothing to ask.
    #[default]
    Through,
    /// It stays where it met it for the rest of its life: snow, ash.
    Settle,
    /// It is thrown back with `bounce` of its speed until it lies still:
    /// chips of ice, sparks.
    Bounce,
    /// It is gone: rain.
    Vanish,
}

impl Landing {
    pub const NAMES: [&'static str; 4] = ["through", "settle", "bounce", "vanish"];
}

/// A continuous particle emitter.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ParticlesComponent {
    /// Whether it is emitting. A script plays and stops it.
    pub playing: bool,
    /// The image every particle draws: one batch for the whole emitter.
    pub texture: String,
    /// Named sprites of `texture`'s sheet, for particles of more than one
    /// picture. Empty, each draws the whole image.
    pub frames: Vec<String>,
    /// Whether a particle goes through the frames as it lives or keeps one.
    pub frame_order: FrameOrder,
    /// Particles a second while playing.
    pub rate: f32,
    /// The most of this emitter's particles alive at once.
    pub max: u32,
    /// Seconds a particle lives, varied by `lifetime_spread` of itself.
    pub lifetime: f32,
    pub lifetime_spread: f32,
    /// World units a second, varied by `speed_spread` of itself.
    pub speed: f32,
    pub speed_spread: f32,
    /// The direction they leave in, in degrees: 0 is right, 90 is up.
    pub direction: f32,
    /// How wide a cone round `direction` they leave in, in degrees; 360 is
    /// every way.
    pub spread: f32,
    pub shape: EmissionShape,
    /// Where the shape sits from the entity, in world units: a runner's feet
    /// rather than its middle.
    pub offset: [f32; 2],
    /// The shape's width and height; a circle or ring reads the width.
    pub shape_size: [f32; 2],
    /// Added to every particle's velocity each second.
    pub gravity: [f32; 2],
    /// How much of its speed a particle loses each second.
    pub drag: f32,
    /// Its size when thrown and when it dies, in world units.
    pub size: f32,
    pub size_end: f32,
    /// Both sizes varied by this much of themselves, from particle to particle.
    pub size_spread: f32,
    /// Colors evenly spaced over a particle's life, blended between: two is a
    /// fade, three a flare that cools.
    pub colors: Vec<[f32; 4]>,
    /// Whether each starts turned a random way.
    pub random_rotation: bool,
    /// Degrees a second it turns.
    pub spin: f32,
    pub space: ParticleSpace,
    pub layer: i32,
    /// Whether its flecks give their own light: drawn at their own colour
    /// however dark the scene, as fireflies and embers are. Off, they are lit
    /// like everything else.
    pub glow: bool,
    /// Whether they cover what is behind them or are added to it.
    pub blend: ParticleBlend,
    /// Particles for every world unit the emitter moves, on top of `rate`:
    /// footprints, a wake, the dust a wheel kicks up. Standing still throws
    /// none of these.
    pub per_distance: f32,
    /// How fast the air carries them, in world units a second, on top of the
    /// way they were thrown. Drag does not wear it off.
    pub wind: [f32; 2],
    /// How fast the air swirls, in world units a second: smoke that curls,
    /// snow that wavers. Particles near each other are carried alike.
    pub turbulence: f32,
    /// How wide one swirl is, in world units.
    pub turbulence_scale: f32,
    /// How many times a second the swirls become others.
    pub turbulence_speed: f32,
    /// What they do on meeting a solid collider that never moves.
    pub landing: Landing,
    /// The share of its speed one keeps when it bounces.
    pub bounce: f32,
    /// The collision layers they land on, as a mask.
    pub land_on: u32,
    /// Seconds of its own path a particle is drawn along: a streak behind a
    /// spark, longer the faster it goes.
    pub trail: f32,
}

impl Default for ParticlesComponent {
    fn default() -> Self {
        Self {
            playing: true,
            texture: String::new(),
            frames: Vec::new(),
            frame_order: FrameOrder::Life,
            rate: 10.0,
            max: 200,
            lifetime: 1.0,
            lifetime_spread: 0.2,
            speed: 2.0,
            speed_spread: 0.3,
            direction: 90.0,
            spread: 30.0,
            shape: EmissionShape::Point,
            offset: [0.0, 0.0],
            shape_size: [1.0, 1.0],
            gravity: [0.0, 0.0],
            drag: 0.0,
            size: 0.1,
            size_end: 0.1,
            size_spread: 0.0,
            colors: vec![[1.0, 1.0, 1.0, 1.0], [1.0, 1.0, 1.0, 0.0]],
            random_rotation: false,
            spin: 0.0,
            space: ParticleSpace::World,
            layer: 0,
            glow: false,
            blend: ParticleBlend::Over,
            per_distance: 0.0,
            wind: [0.0, 0.0],
            turbulence: 0.0,
            turbulence_scale: 2.0,
            turbulence_speed: 0.2,
            landing: Landing::Through,
            bounce: 0.4,
            land_on: u32::MAX,
            trail: 0.0,
        }
    }
}

impl SceneComponent for ParticlesComponent {
    const TYPE_NAME: &'static str = "sindri.particles";
}

/// Why an emitter was refused, naming the field.
#[derive(Clone, Copy, Debug, Eq, PartialEq, thiserror::Error)]
#[error("`{field}` {expected}")]
pub struct ParticlesError {
    pub field: &'static str,
    pub expected: &'static str,
}

impl ParticlesComponent {
    /// The emitter, or the first field that cannot be used.
    pub fn validate(&self) -> Result<(), ParticlesError> {
        let fail = |field, expected| Err(ParticlesError { field, expected });
        let at_least_zero = [
            ("rate", self.rate),
            ("per_distance", self.per_distance),
            ("lifetime_spread", self.lifetime_spread),
            ("speed", self.speed),
            ("speed_spread", self.speed_spread),
            ("drag", self.drag),
            ("size", self.size),
            ("size_end", self.size_end),
            ("size_spread", self.size_spread),
            ("turbulence", self.turbulence),
            ("turbulence_speed", self.turbulence_speed),
            ("bounce", self.bounce),
            ("trail", self.trail),
            ("shape_size", self.shape_size[0]),
            ("shape_size", self.shape_size[1]),
        ];
        for (field, value) in at_least_zero {
            if !value.is_finite() || value < 0.0 {
                return fail(field, "must be a finite number of at least 0");
            }
        }
        if !self.lifetime.is_finite() || self.lifetime <= 0.0 {
            return fail("lifetime", "must be a finite number above 0");
        }
        if !self.turbulence_scale.is_finite() || self.turbulence_scale <= 0.0 {
            return fail("turbulence_scale", "must be a finite number above 0");
        }
        let finite = [self.direction, self.spread, self.spin];
        let vectors = self.gravity.iter().chain(&self.offset).chain(&self.wind);
        if !finite.iter().chain(vectors).all(|value| value.is_finite()) {
            return fail(
                "direction",
                "spread, spin, gravity, offset and wind must be finite",
            );
        }
        if self.frames.iter().any(|frame| frame.trim().is_empty()) {
            return fail("frames", "must each name a sprite of the texture's sheet");
        }
        if self.colors.iter().flatten().any(|value| !value.is_finite()) {
            return fail("colors", "must be finite numbers");
        }
        Ok(())
    }

    /// The sprites its `frames` name, each as a reference of its own.
    #[must_use]
    pub fn pictures(&self) -> Vec<String> {
        let sheet = self.texture.split('#').next().unwrap_or_default();
        let named = |frame: &String| format!("{sheet}#{frame}");
        self.frames.iter().map(named).collect()
    }

    /// The color `through` of the way through a particle's life, 0 to 1.
    #[must_use]
    pub fn color_at(colors: &[[f32; 4]], through: f32) -> [f32; 4] {
        match colors {
            [] => [1.0; 4],
            [only] => *only,
            _ => {
                #[allow(clippy::cast_precision_loss)]
                let scaled = through.clamp(0.0, 1.0) * (colors.len() - 1) as f32;
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let index = (scaled.floor() as usize).min(colors.len() - 2);
                #[allow(clippy::cast_precision_loss)]
                let t = scaled - index as f32;
                let [from, to] = [colors[index], colors[index + 1]];
                std::array::from_fn(|channel| {
                    (to[channel] - from[channel]).mul_add(t, from[channel])
                })
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::ParticlesComponent;

    #[test]
    fn a_ramp_blends_between_its_stops() {
        let ramp = [[1.0, 0.0, 0.0, 1.0], [0.0, 0.0, 1.0, 0.0]];
        let middle = ParticlesComponent::color_at(&ramp, 0.5);
        assert!((middle[0] - 0.5).abs() < 1.0e-6 && (middle[3] - 0.5).abs() < 1.0e-6);
        let end = ParticlesComponent::color_at(&ramp, 1.0);
        assert!((end[2] - 1.0).abs() < 1.0e-6);
    }

    #[test]
    fn a_three_stop_ramp_passes_through_its_middle() {
        let ramp = [[0.0; 4], [1.0; 4], [0.0; 4]];
        let middle = ParticlesComponent::color_at(&ramp, 0.5);
        assert!((middle[0] - 1.0).abs() < 1.0e-6);
    }

    #[test]
    fn a_nonsense_emitter_names_its_field() {
        let broken = ParticlesComponent {
            lifetime: 0.0,
            ..ParticlesComponent::default()
        };
        assert_eq!(broken.validate().unwrap_err().field, "lifetime");
        assert!(ParticlesComponent::default().validate().is_ok());
    }
}
