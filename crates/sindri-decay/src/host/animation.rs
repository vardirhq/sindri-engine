//! Playing an authored clip, and asking where it has got to.
//!
//! Two halves that live in two places, deliberately. *Which* clip an entity
//! plays is authored state and belongs in the world, so `play` and `stop` write
//! the component and the cursor follows on the next advance. *Where* that clip
//! has got to is derived, and lives beside the world in `SpriteAnimations`,
//! because advancing an animation must not dirty the scene it came from.
//!
//! Scripts run before animations advance, which is what makes this ordering
//! work: a script names a clip, and the advance in the same fixed step is the
//! one that starts it. Reads answer for the step that has already happened,
//! which is what `is_finished` has to mean — a clip cannot finish during the
//! frame a script asks about it.

use decay_ir::Path;
use decay_runtime::{RuntimeError, Value};
use sindri_core::{EntityId, SceneComponent};
use sindri_scene::{ModelAnimationComponent, SpriteAnimationComponent};

use crate::surface::AnimationCall;

use super::WorldHost;
use super::convert::number;

/// The component a sprite's clips are authored in.
const SPRITE: &str = SpriteAnimationComponent::TYPE_NAME;

/// The component that says which of a model's clips plays.
const MODEL: &str = ModelAnimationComponent::TYPE_NAME;

/// The field naming the clip that plays, or nothing.
const PLAYING: &str = "playing";

/// The field scaling how fast it plays.
const SPEED: &str = "speed";

impl WorldHost<'_> {
    pub(super) fn animation_call(
        &mut self,
        call: AnimationCall,
        path: &Path,
        args: &[Value],
    ) -> Result<Value, RuntimeError> {
        let target = self.entity_argument(path, args, 0, "the animation")?;
        let model = self.animates_model(target);
        match call {
            AnimationCall::Play => self.play_clip(target, path, args),
            AnimationCall::FadeTo => {
                let seconds = numbered(path, args, 2)?;
                if !model {
                    return Err(RuntimeError::Host(format!(
                        "{} needs a {MODEL} on that entity, and it has none",
                        path.dotted()
                    )));
                }
                if seconds < 0.0 {
                    return Err(RuntimeError::Host(format!(
                        "{} cannot take {seconds} seconds",
                        path.dotted()
                    )));
                }
                self.play_clip(target, path, args)?;
                if let Some(animations) = self.model_animations.as_mut() {
                    #[allow(clippy::cast_possible_truncation)]
                    animations.fade_next(target, seconds as f32);
                }
                Ok(Value::Unit)
            }
            AnimationCall::Restart => {
                if let Some(animations) = self.animations.as_mut() {
                    animations.restart(target);
                }
                if let Some(animations) = self.model_animations.as_mut() {
                    animations.restart(target);
                }
                Ok(Value::Unit)
            }
            AnimationCall::Stop => self.write_playing(target, serde_json::Value::Null, path),
            AnimationCall::Speed => {
                let speed = numbered(path, args, 1)?;
                self.write_field(
                    target,
                    component_of(model),
                    SPEED,
                    serde_json::Value::from(speed),
                    path,
                )
            }
            AnimationCall::Fired => {
                let Some(Value::String(name)) = args.get(1) else {
                    return Err(RuntimeError::Host(format!(
                        "{} names its event with text",
                        path.dotted()
                    )));
                };
                Ok(Value::Bool(
                    self.animations
                        .as_ref()
                        .is_some_and(|animations| animations.fired(target, name)),
                ))
            }
            AnimationCall::Finished => Ok(Value::Bool(
                self.animations
                    .as_ref()
                    .is_some_and(|animations| animations.is_finished(target))
                    || self
                        .model_animations
                        .as_ref()
                        .is_some_and(|animations| animations.is_finished(target)),
            )),
            AnimationCall::Time => {
                let sprite = self
                    .animations
                    .as_ref()
                    .and_then(|animations| animations.time(target));
                let model = self
                    .model_animations
                    .as_ref()
                    .and_then(|animations| animations.time(target));
                Ok(Value::Number(f64::from(model.or(sprite).unwrap_or(0.0))))
            }
            // Zero for an entity playing nothing, which is the frame anything
            // that is playing starts on: a script asking where a stopped clip
            // has got to is asking about its beginning.
            AnimationCall::Frame => Ok(Value::Number(
                self.animations
                    .as_ref()
                    .and_then(|animations| animations.frame(target))
                    // Through `u32` so the conversion is exact rather than
                    // nearly so. A clip with more frames than that is not a
                    // clip, and saturating keeps "not playing" as its own
                    // answer instead of folding it in with an absurd index.
                    .map_or(0.0, |frame| {
                        f64::from(u32::try_from(frame).unwrap_or(u32::MAX))
                    }),
            )),
            AnimationCall::Clip => Ok(Value::String(self.playing_clip(target))),
        }
    }

    /// Whether an entity's clips are its model's rather than its sprite's.
    fn animates_model(&self, target: EntityId) -> bool {
        self.world
            .get(target)
            .is_some_and(|data| data.components.contains_key(MODEL))
    }

    fn play_clip(
        &mut self,
        target: EntityId,
        path: &Path,
        args: &[Value],
    ) -> Result<Value, RuntimeError> {
        let Some(Value::String(clip)) = args.get(1) else {
            return Err(RuntimeError::Host(format!(
                "{} names its clip with text",
                path.dotted()
            )));
        };
        self.write_playing(target, serde_json::Value::String(clip.clone()), path)
    }

    /// The clip an entity's component says is playing, or an empty string.
    ///
    /// Read from the world rather than from the cursor beside it, so a clip
    /// named this step answers as playing before the advance that starts it.
    fn playing_clip(&self, target: EntityId) -> String {
        self.world
            .get(target)
            .and_then(|data| {
                data.components
                    .get(component_of(self.animates_model(target)))
            })
            .and_then(|payload| payload.get(PLAYING))
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default()
            .to_owned()
    }

    fn write_playing(
        &mut self,
        target: EntityId,
        clip: serde_json::Value,
        path: &Path,
    ) -> Result<Value, RuntimeError> {
        let component = component_of(self.animates_model(target));
        self.write_field(target, component, PLAYING, clip, path)
    }

    /// Writes one field of the animation component, or says why it could not.
    ///
    /// An entity with no animation component is an error rather than a silent
    /// nothing, for the reason the rest of this surface gives: a script telling
    /// something to play a clip it cannot hold is a mistake worth hearing about
    /// on the frame it happens.
    pub(super) fn write_field(
        &mut self,
        target: EntityId,
        component: &str,
        field: &str,
        value: serde_json::Value,
        path: &Path,
    ) -> Result<Value, RuntimeError> {
        let Some(data) = self.world.get_mut(target) else {
            return Ok(Value::Unit);
        };
        let Some(payload) = data.components.get_mut(component) else {
            return Err(RuntimeError::Host(format!(
                "{} needs a {component} on that entity, and it has none",
                path.dotted()
            )));
        };
        let Some(fields) = payload.as_object_mut() else {
            return Err(RuntimeError::Host(format!(
                "{}'s {component} is not an object",
                path.dotted()
            )));
        };
        // Writing the value it already holds is not a write. A script says what
        // state it is in every frame, so most of these calls are the same
        // answer as last frame, and a scene should not be touched for that.
        if fields.get(field) == Some(&value) {
            return Ok(Value::Unit);
        }
        fields.insert(field.to_owned(), value);
        Ok(Value::Unit)
    }
}

const fn component_of(model: bool) -> &'static str {
    if model { MODEL } else { SPRITE }
}

fn numbered(path: &Path, args: &[Value], index: usize) -> Result<f64, RuntimeError> {
    let value = args
        .get(index)
        .ok_or_else(|| RuntimeError::Host(format!("{} wants more arguments", path.dotted())))?;
    number(path, value)
}
