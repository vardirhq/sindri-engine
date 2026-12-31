//! The pool a burst throws flecks into.

use std::collections::BTreeMap;
use std::time::Duration;

use sindri_core::Rng;

use super::EffectBurstComponent;
use super::motion::{Air, Manner, Surface};

/// One fleck: everything it needs and nothing it does not.
///
/// Plain values in one array. There is no identity here because nothing can
/// hold one — that is what makes the whole population a single pass over
/// contiguous memory rather than a scan of a world.
#[derive(Clone, Copy, Debug)]
pub struct Fleck {
    pub position: [f32; 2],
    pub velocity: [f32; 2],
    /// Seconds left to live.
    pub remaining: f32,
    /// Seconds it started with, so a fade knows how far through it is.
    pub lifetime: f32,
    pub size: f32,
    pub tint: [f32; 4],
    pub fade: bool,
    pub drag: f32,
    pub layer: i32,
    /// Which texture binding this draws, as an index into the batch's own list.
    pub texture: usize,
    /// Radians it is turned, and turns a second.
    pub rotation: f32,
    pub spin: f32,
    /// Its size as it dies; `size` is its size when thrown.
    pub size_end: f32,
    /// Added to its velocity each second.
    pub gravity: [f32; 2],
    /// Which of the pool's color ramps it draws through, instead of `tint`.
    pub ramp: Option<usize>,
    /// The emitter that threw it, if one did rather than a burst.
    pub emitter: Option<super::EmitterId>,
    pub light: FleckLight,
    /// What it shares with the rest of its emitter's: its pictures, the air it
    /// drifts in, what it lands on. Nothing at all for most.
    pub manner: Option<usize>,
    /// Which of its pictures it keeps, for one that shows a random one.
    pub frame: usize,
    /// How fast it is really going, the air it drifts in included.
    pub moving: [f32; 2],
    /// Whether it has landed and lies still for the rest of its life.
    pub resting: bool,
}

/// Whose light a fleck is seen by.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FleckLight {
    /// The scene's, like everything else in it.
    #[default]
    Lit,
    /// Its own: drawn at its own colour however dark the scene, as a firefly
    /// or an ember is.
    Glowing,
    /// It is light itself, added to what is behind it.
    Added,
}

/// Where a fleck's picture goes: its middle, its length and height, and how far
/// it is turned, in radians.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FleckLie {
    pub center: [f32; 2],
    pub size: [f32; 2],
    pub rotation: f32,
}

impl Fleck {
    /// How far through its life it is, 0 to 1.
    #[must_use]
    pub fn through(self) -> f32 {
        if self.lifetime <= 0.0 {
            return 1.0;
        }
        1.0 - (self.remaining / self.lifetime).clamp(0.0, 1.0)
    }

    /// The size this draws right now.
    #[must_use]
    pub fn drawn_size(self) -> f32 {
        (self.size_end - self.size).mul_add(self.through(), self.size)
    }

    /// How long it has lived, in seconds.
    #[must_use]
    pub fn age(self) -> f32 {
        (self.lifetime - self.remaining).max(0.0)
    }

    /// The color this draws right now, fade included.
    #[must_use]
    pub fn drawn_tint(self) -> [f32; 4] {
        if !self.fade || self.lifetime <= 0.0 {
            return self.tint;
        }
        let left = (self.remaining / self.lifetime).clamp(0.0, 1.0);
        [
            self.tint[0],
            self.tint[1],
            self.tint[2],
            self.tint[3] * left,
        ]
    }
}

/// Every live fleck, and the stream their motion comes from.
///
/// Runtime state beside the world, derived from what a scene authors and never
/// serialized — the same shape as `SpriteAnimations`, `ScenePhysics2d` and
/// `ScreenUi`.
#[derive(Clone, Debug)]
pub struct Effects2d {
    flecks: Vec<Fleck>,
    capacity: usize,
    /// Where a fleck's direction and speed come from.
    ///
    /// **Its own stream, never the run's.** A fleck drawn from the gameplay
    /// stream would shift every number after it, so turning an explosion up
    /// would change which enemies spawned — a seeded run has to mean the same
    /// run whatever it looked like.
    pub(super) rng: Rng,
    /// The textures this pool's flecks name, in the order they were first seen.
    ///
    /// Resolved once at emission rather than per frame, because a texture
    /// lookup per fleck per frame is exactly the per-frame cost this whole
    /// thing exists to avoid.
    textures: Vec<String>,
    /// The emitters' color ramps, found the way textures are.
    pub(super) ramps: Vec<Vec<[f32; 4]>>,
    /// What the flecks of one emitter share, found the way textures are.
    pub(super) manners: Vec<Manner>,
    /// The moving air every drifting fleck is in.
    air: Air,
    /// What each emitter carries between steps.
    pub(super) emitters: BTreeMap<super::EmitterId, super::emitter::EmitterState>,
    /// The names of named emitter parts, so an [`super::EmitterId`] carries a
    /// number rather than a string and a fleck stays cheap to copy.
    pub(super) part_names: Vec<String>,
    /// How many flecks were dropped for want of room, since the last look.
    overflowed: usize,
}

impl Default for Effects2d {
    fn default() -> Self {
        Self::with_capacity(Self::DEFAULT_CAPACITY)
    }
}

impl Effects2d {
    /// How many flecks a pool holds when nobody has said.
    ///
    /// Comfortably past what the measurement showed a frame can afford as
    /// entities, and a fraction of what it costs here: `docs/effect-scaling.md`
    /// puts eight thousand at 0.018 ms.
    pub const DEFAULT_CAPACITY: usize = 8_192;

    /// The stream flecks are drawn from.
    ///
    /// A different one from the run's, deliberately and permanently.
    const EFFECT_STREAM: u64 = 0x_E77E_C750;

    #[must_use]
    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            flecks: Vec::with_capacity(capacity),
            capacity,
            rng: Rng::with_stream(0, Self::EFFECT_STREAM),
            textures: Vec::new(),
            ramps: Vec::new(),
            manners: Vec::new(),
            air: Air::default(),
            emitters: BTreeMap::new(),
            part_names: Vec::new(),
            overflowed: 0,
        }
    }

    /// How many flecks are alive.
    #[must_use]
    pub fn live(&self) -> usize {
        self.flecks.len()
    }

    /// How many flecks the pool has room for.
    #[must_use]
    pub const fn capacity(&self) -> usize {
        self.capacity
    }

    /// How many flecks have been dropped for want of room.
    ///
    /// Worth reporting rather than hiding: a game whose explosions quietly stop
    /// appearing at the busiest moment should be able to find out why.
    #[must_use]
    pub const fn overflowed(&self) -> usize {
        self.overflowed
    }

    /// Every live fleck.
    #[must_use]
    pub fn flecks(&self) -> &[Fleck] {
        &self.flecks
    }

    /// The color a fleck draws right now: its emitter's ramp, or its tint.
    #[must_use]
    pub fn color_of(&self, fleck: &Fleck) -> [f32; 4] {
        fleck
            .ramp
            .and_then(|ramp| self.ramps.get(ramp))
            .map_or_else(
                || fleck.drawn_tint(),
                |ramp| super::ParticlesComponent::color_at(ramp, fleck.through()),
            )
    }

    /// The texture a fleck's index names.
    #[must_use]
    pub fn texture(&self, index: usize) -> Option<&str> {
        self.textures.get(index).map(String::as_str)
    }

    /// The texture a fleck shows right now: its emitter's one picture, or the
    /// one of several its age or its luck has it at. An index for
    /// [`Self::texture`].
    #[must_use]
    pub fn texture_of(&self, fleck: &Fleck) -> usize {
        fleck
            .manner
            .and_then(|manner| self.manners.get(manner))
            .and_then(|manner| manner.picture(fleck))
            .unwrap_or(fleck.texture)
    }

    /// How a fleck lies right now: as wide as it is tall and turned as it is
    /// turned, or with a trail, along the way it is going with its front where
    /// the fleck is and the rest drawn out behind.
    #[must_use]
    pub fn lie_of(&self, fleck: &Fleck) -> FleckLie {
        let size = fleck.drawn_size();
        let trail = self.trail_of(fleck);
        if trail <= 0.0 {
            return FleckLie {
                center: fleck.position,
                size: [size, size],
                rotation: fleck.rotation,
            };
        }
        let rotation = fleck.moving[1].atan2(fleck.moving[0]);
        let back = trail / -2.0;
        FleckLie {
            center: [
                rotation.cos().mul_add(back, fleck.position[0]),
                rotation.sin().mul_add(back, fleck.position[1]),
            ],
            size: [size + trail, size],
            rotation,
        }
    }

    /// How far behind a fleck its trail reaches right now, in world units.
    pub(super) fn trail_of(&self, fleck: &Fleck) -> f32 {
        fleck
            .manner
            .and_then(|manner| self.manners.get(manner))
            .map_or(0.0, |manner| manner.trail(fleck))
    }

    /// Every texture the pool's flecks name, for [`Self::texture`]'s indices.
    #[must_use]
    pub fn textures(&self) -> &[String] {
        &self.textures
    }

    /// Throws one burst at a place.
    ///
    /// Returns how many flecks were made, which is fewer than asked for when the
    /// pool is full.
    pub fn burst(&mut self, burst: &EffectBurstComponent, at: [f32; 2]) -> usize {
        let texture = self.texture_index(&burst.texture);
        let mut made = 0;
        for _ in 0..burst.count {
            if !self.make_room() {
                break;
            }
            let angle = self.rng.next_f32() * std::f32::consts::TAU;
            // `1 ± spread`, so a spread of zero is a clean ring and the default
            // is a spray.
            let scale = burst
                .spread
                .mul_add(self.rng.next_f32().mul_add(2.0, -1.0), 1.0)
                .max(0.0);
            let speed = burst.speed * scale;
            self.flecks.push(Fleck {
                position: at,
                velocity: [angle.cos() * speed, angle.sin() * speed],
                remaining: burst.lifetime,
                lifetime: burst.lifetime,
                size: burst.size,
                tint: burst.tint,
                fade: burst.fade,
                drag: burst.drag,
                layer: burst.layer,
                texture,
                rotation: 0.0,
                spin: 0.0,
                size_end: burst.size,
                gravity: [0.0, 0.0],
                ramp: None,
                emitter: None,
                light: FleckLight::Lit,
                manner: None,
                frame: 0,
                moving: [0.0, 0.0],
                resting: false,
            });
            made += 1;
        }
        made
    }

    /// Moves every live fleck, and where every emitter last stood, by `by`:
    /// what a floating origin does when it moves the world, so smoke drifting
    /// over a fire moves with the fire.
    pub fn shift(&mut self, by: [f32; 2]) {
        for fleck in &mut self.flecks {
            fleck.position[0] += by[0];
            fleck.position[1] += by[1];
        }
        for emitter in self.emitters.values_mut() {
            emitter.shift(by);
        }
    }

    /// [`Self::advance_over`] with nothing to land on.
    pub fn advance(&mut self, delta: Duration) {
        self.advance_over(delta, |_, _, _| None);
    }

    /// Moves every fleck on, and retires the ones that ran out.
    ///
    /// `ground` answers what solid thing lies between two places, among the
    /// collision layers of a mask. Only a fleck whose emitter says it lands is
    /// ever asked about, so the rest cost what they always did.
    ///
    /// One pass, in place, with a swap-remove for the dead: the order flecks are
    /// drawn in does not matter because they are all on one layer and all in one
    /// batch, which is what lets the cheapest removal be the right one.
    pub fn advance_over(
        &mut self,
        delta: Duration,
        ground: impl Fn([f32; 2], [f32; 2], u32) -> Option<Surface>,
    ) {
        let seconds = delta.as_secs_f32();
        if seconds <= 0.0 {
            return;
        }
        self.air.advance(delta);
        let mut index = 0;
        while index < self.flecks.len() {
            let fleck = &mut self.flecks[index];
            let manner = fleck.manner.and_then(|manner| self.manners.get(manner));
            if !fleck.goes_on(manner, &self.air, seconds, &ground) {
                let retired = self.flecks.swap_remove(index);
                self.retired(retired);
                continue;
            }
            index += 1;
        }
    }

    /// Forgets every fleck, which is what stopping a scene means.
    pub fn clear(&mut self) {
        self.flecks.clear();
        self.emitters.clear();
        self.overflowed = 0;
        self.air = Air::default();
        self.rng = Rng::with_stream(0, Self::EFFECT_STREAM);
    }

    /// Frees a place for one more fleck, retiring the oldest when the pool is
    /// full. False when there is no room to be had at all.
    pub(super) fn make_room(&mut self) -> bool {
        if self.flecks.len() < self.capacity {
            return true;
        }
        // The newest action is the one worth seeing. A fleck from four hundred
        // milliseconds ago is not what someone is looking at.
        if self.flecks.is_empty() {
            return false;
        }
        let retired = self.flecks.swap_remove(0);
        self.retired(retired);
        self.overflowed += 1;
        true
    }

    pub(super) fn push(&mut self, fleck: Fleck) {
        self.flecks.push(fleck);
    }

    pub(super) fn flecks_mut(&mut self) -> &mut [Fleck] {
        &mut self.flecks
    }

    /// Lets an emitter know one of its particles is gone.
    fn retired(&mut self, fleck: Fleck) {
        if let Some(state) = fleck
            .emitter
            .and_then(|emitter| self.emitters.get_mut(&emitter))
        {
            state.live = state.live.saturating_sub(1);
        }
    }

    /// Where this texture sits in the pool's list, adding it if it is new.
    pub(super) fn texture_index(&mut self, texture: &str) -> usize {
        if let Some(found) = self.textures.iter().position(|known| known == texture) {
            return found;
        }
        self.textures.push(texture.to_owned());
        self.textures.len() - 1
    }
}

#[cfg(test)]
#[path = "pool_tests.rs"]
mod tests;
