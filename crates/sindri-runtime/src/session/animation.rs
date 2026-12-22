//! Animation and sequence playback between scripts and camera following.
use sindri_core::World;
use sindri_decay::AudioCommand;
use sindri_scene::SpriteAnimations;

use super::Session;
use crate::RuntimeError;

impl Session {
    #[must_use]
    pub const fn animations(&self) -> &SpriteAnimations {
        &self.animations
    }

    /// Where each playing sequence has got to.
    #[must_use]
    pub const fn sequences(&self) -> &sindri_scene::Sequences {
        &self.sequences
    }

    /// Where each animated model has got to.
    #[must_use]
    pub const fn model_animations(&self) -> &sindri_scene::ModelAnimations {
        &self.model_animations
    }

    pub(super) fn step_animations(
        &mut self,
        world: &mut World,
        delta_seconds: f32,
        problems: &mut Vec<String>,
    ) -> Result<(), RuntimeError> {
        self.animations
            .advance(world, &self.components, delta_seconds)?;
        let unplayed = self
            .model_animations
            .advance(world, &self.components, delta_seconds)?;
        problems.extend(
            unplayed
                .into_iter()
                .map(|problem| format!("Model Animation: {problem}")),
        );
        // After the scripts, so a sequence a script named this step starts
        // now, and before the cameras, so one that moves a camera is followed.
        let played = self
            .sequences
            .advance(world, &self.components, delta_seconds)?;
        for (_, problem) in &played.problems {
            problems.push(format!("Sequence: {problem}"));
        }
        self.pending_audio
            .extend(played.sounds.into_iter().map(|sound| AudioCommand::Play {
                bus: sound.bus().to_owned(),
                clip: sound.clip,
                volume: sound.volume,
            }));
        Ok(())
    }
}
