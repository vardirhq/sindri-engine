//! Playing a rigged model's clips.
//!
//! The clips come with the model, so the component beside `sindri.model` only
//! says which one plays and how. As with a sprite's animation, that much is
//! authored and lives in the scene, and where a clip has got to is runtime
//! state held beside the world in [`ModelAnimations`].
//!
//! What is held is times, not poses. A game's rules wait on a clip ending
//! whether or not anything draws it, so stepping needs a clip's length and
//! nothing else, and [`ModelAnimations::pose`] works out the pose for whatever
//! does the drawing.

use std::collections::BTreeMap;

use serde::Deserialize;
use sindri_core::{
    AssetId, ComponentRegistryError, ComponentSchemaRegistry, Decoded, EntityId, SceneComponent,
    World,
};
use sindri_render::{ModelPose, ModelRig};

use crate::ModelComponent;

#[cfg(test)]
mod tests;

/// Which of a model's clips plays. Sits beside `sindri.model`.
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct ModelAnimationComponent {
    /// The clip playing, by its name in the model, or nothing for the pose the
    /// model was made in.
    #[serde(default)]
    pub playing: Option<String>,
    /// A multiplier on time. Zero holds the pose.
    #[serde(default = "normal_speed")]
    pub speed: f32,
    /// How many seconds a change of clip takes, moving smoothly from one to
    /// the other. Zero changes at once.
    #[serde(default = "gentle_fade")]
    pub fade: f32,
    /// The clips that play once and hold their end, such as a jump or an
    /// attack. Every other clip repeats.
    #[serde(default)]
    pub once: Vec<String>,
}

const fn normal_speed() -> f32 {
    1.0
}

const fn gentle_fade() -> f32 {
    0.2
}

impl SceneComponent for ModelAnimationComponent {
    const TYPE_NAME: &'static str = "sindri.animation.model";
}

/// A clip playing, or the model at rest, over whatever is below it.
#[derive(Clone, Debug, PartialEq)]
struct Layer {
    clip: Option<String>,
    time: f32,
    finished: bool,
    /// How long it has been coming in, of how long that takes.
    shown: f32,
    fade: f32,
}

impl Layer {
    const fn new(clip: Option<String>, fade: f32) -> Self {
        Self {
            clip,
            time: 0.0,
            finished: false,
            shown: 0.0,
            fade,
        }
    }

    fn weight(&self) -> f32 {
        if self.shown >= self.fade {
            1.0
        } else {
            self.shown / self.fade
        }
    }
}

/// More changes than this inside one fade drop the oldest, by then hidden
/// under all the others.
const MAX_LAYERS: usize = 8;

/// Where every animated model in a world has got to.
#[derive(Clone, Debug, Default)]
pub struct ModelAnimations {
    /// Each model's clips and how long they are, as the host bound them.
    clips: BTreeMap<AssetId, BTreeMap<String, f32>>,
    /// For each entity, from the bottom up. The last is the one playing.
    layers: BTreeMap<EntityId, Vec<Layer>>,
    /// Fades a script asked for, for the change it made in the same step.
    fades: BTreeMap<EntityId, f32>,
    authored: Decoded<ModelAnimationComponent>,
    models: Decoded<ModelComponent>,
}

impl ModelAnimations {
    /// Says which clips a model has and how many seconds each lasts.
    pub fn bind(&mut self, model: AssetId, clips: BTreeMap<String, f32>) {
        self.clips.insert(model, clips);
    }

    /// Takes the clips bound to `newer`, for playback put back to an earlier
    /// moment while the models it plays have been loaded again since.
    pub fn take_clips(&mut self, newer: &mut Self) {
        self.clips = std::mem::take(&mut newer.clips);
    }

    /// Moves every animated model on by `delta_seconds`, and says what could
    /// not be played.
    ///
    /// A model whose clips are not bound, because it is still loading, plays
    /// without looping or ending until they are.
    pub fn advance(
        &mut self,
        world: &World,
        components: &ComponentSchemaRegistry,
        delta_seconds: f32,
    ) -> Result<Vec<String>, ComponentRegistryError> {
        self.advance_where(world, components, delta_seconds, |_| true)
    }

    /// As [`Self::advance`], for the entities `plays` picks. The others stop.
    pub fn advance_where(
        &mut self,
        world: &World,
        components: &ComponentSchemaRegistry,
        delta_seconds: f32,
        plays: impl Fn(EntityId) -> bool,
    ) -> Result<Vec<String>, ComponentRegistryError> {
        let mut problems = Vec::new();
        let mut live = BTreeMap::new();
        for (entity, animation) in self.authored.query(components, world)? {
            if !plays(entity) {
                continue;
            }
            let model = self.models.get(components, world, entity)?;
            let clips = model.and_then(|model| self.clips.get(&model.asset));
            let mut playing = animation.playing.clone();
            if let (Some(name), Some(clips)) = (&playing, clips)
                && !clips.contains_key(name)
            {
                let known: Vec<_> = clips.keys().map(String::as_str).collect();
                problems.push(format!(
                    "the model has no clip named {name:?}; it has {}",
                    if known.is_empty() {
                        "none".to_owned()
                    } else {
                        known.join(", ")
                    }
                ));
                playing = None;
            }
            let usable = |value: f32| value.is_finite() && value >= 0.0;
            if !usable(animation.speed) || !usable(animation.fade) {
                problems.push(format!(
                    "a model's animation speed and fade must be zero or more, and these are {} and {}",
                    animation.speed, animation.fade
                ));
            }
            let speed = if usable(animation.speed) {
                animation.speed
            } else {
                0.0
            };
            let asked = self.fades.get(&entity).copied().unwrap_or(animation.fade);
            let fade = if usable(asked) { asked } else { 0.0 };

            let mut layers = self.layers.remove(&entity).unwrap_or_default();
            match layers.last() {
                // Appearing is not a change: a figure starts in its clip.
                None => layers.push(Layer::new(playing, 0.0)),
                Some(top) if top.clip != playing => layers.push(Layer::new(playing, fade)),
                Some(_) => {}
            }
            for layer in &mut layers {
                layer.shown += delta_seconds;
                let Some(clip) = &layer.clip else {
                    continue;
                };
                let length = clips.and_then(|clips| clips.get(clip)).copied();
                step(
                    layer,
                    length,
                    animation.once.contains(clip),
                    delta_seconds * speed,
                );
            }
            // What is wholly covered no longer shows.
            if let Some(covering) = layers.iter().rposition(|layer| layer.weight() >= 1.0) {
                layers.drain(..covering);
            }
            if layers.len() > MAX_LAYERS {
                layers.drain(..layers.len() - MAX_LAYERS);
            }
            live.insert(entity, layers);
        }
        self.fades.clear();
        self.layers = live;
        Ok(problems)
    }

    /// How an entity's model stands, or `None` for one nothing has advanced.
    #[must_use]
    pub fn pose(&self, entity: EntityId, rig: &ModelRig) -> Option<ModelPose> {
        let layers = self.layers.get(&entity)?;
        let sample = |layer: &Layer| {
            let clip = layer.clip.as_deref().and_then(|name| rig.clip(name));
            clip.map_or_else(|| rig.rest().clone(), |clip| rig.sample(clip, layer.time))
        };
        let (bottom, above) = layers.split_first()?;
        let mut pose = sample(bottom);
        for layer in above {
            pose.mix(&sample(layer), layer.weight());
        }
        Some(pose)
    }

    fn playing(&self, entity: EntityId) -> Option<&Layer> {
        let top = self.layers.get(&entity)?.last()?;
        top.clip.is_some().then_some(top)
    }

    /// How many seconds into its clip an entity is, not counting speed.
    #[must_use]
    pub fn time(&self, entity: EntityId) -> Option<f32> {
        self.playing(entity).map(|layer| layer.time)
    }

    /// Whether a clip that plays once has reached its end and is holding there.
    #[must_use]
    pub fn is_finished(&self, entity: EntityId) -> bool {
        self.playing(entity).is_some_and(|layer| layer.finished)
    }

    /// Makes the clip an entity changes to in this step come in over `seconds`,
    /// whatever its component says.
    pub fn fade_next(&mut self, entity: EntityId, seconds: f32) {
        self.fades.insert(entity, seconds);
    }

    /// Plays an entity's clip again from its start, at once.
    pub fn restart(&mut self, entity: EntityId) {
        if let Some(layer) = self
            .layers
            .get_mut(&entity)
            .and_then(|layers| layers.last_mut())
        {
            layer.time = 0.0;
            layer.finished = false;
        }
    }
}

fn step(layer: &mut Layer, length: Option<f32>, once: bool, seconds: f32) {
    layer.time += seconds;
    let Some(length) = length else {
        return;
    };
    layer.finished = once && layer.time >= length;
    if layer.finished {
        layer.time = length;
    } else if length > 0.0 {
        layer.time %= length;
    } else {
        layer.time = 0.0;
    }
}
