//! Moving between the scenes a project carries.

use sindri_core::World;

use super::Session;
use crate::RuntimeError;

impl Session {
    /// Performs a scene change a script asked for, if one did.
    ///
    /// Between frames, never inside one: the script that asked is running in
    /// the scene being left, from a world this rearranges underneath it. The
    /// scene it came from is switched off rather than unloaded, so walking back
    /// in finds it as it was.
    pub(super) fn follow_scene_request(&mut self, world: &mut World) -> Result<(), RuntimeError> {
        self.follow_move(world)?;
        self.follow_unload(world)
    }

    /// Throws away the scenes a script asked to, after any move, so a scene
    /// can be left and thrown away in one frame. The scene being played is
    /// never thrown away: a game playing nothing has no meaning, and a script
    /// that asked for it has the scene it is in to restart instead.
    fn follow_unload(&mut self, world: &mut World) -> Result<(), RuntimeError> {
        let Some(channel) = self.channel.as_mut() else {
            return Ok(());
        };
        for name in channel.take_unload() {
            if self.loaded.active() == Some(name.as_str()) {
                continue;
            }
            self.loaded.unload(world, &name).map_err(|source| {
                sindri_core::SceneSwitchError::Unload {
                    scene: name.clone(),
                    source,
                }
            })?;
        }
        Ok(())
    }

    fn follow_move(&mut self, world: &mut World) -> Result<(), RuntimeError> {
        let Some(channel) = self.channel.as_mut() else {
            return Ok(());
        };
        let Some(wanted) = channel.take() else {
            return Ok(());
        };
        let fresh = channel.take_fresh();
        if fresh {
            // Started over: what the scene was is thrown away first, so it
            // loads from its document as it did the first time, even when it
            // is the scene already being played.
            self.loaded.unload(world, &wanted).map_err(|source| {
                sindri_core::SceneSwitchError::Unload {
                    scene: wanted.clone(),
                    source,
                }
            })?;
        } else if self.loaded.active() == Some(wanted.as_str()) {
            // Already there. Not an error: two doors into one room, or a script
            // asking twice, should be a no-op rather than a reload that threw
            // the room's state away.
            return Ok(());
        }
        let document = self
            .scenes
            .get(&wanted)
            .ok_or_else(|| RuntimeError::UnknownScene(wanted.clone()))?;
        // Asked before the move, and nothing if that scene was just thrown away.
        let left = self.loaded.active().and_then(|name| self.loaded.root(name));
        self.loaded
            .enter_with(world, &wanted, document, &self.prefabs)?;
        if let Some(root) = left {
            self.scripts.set_aside(world, root);
        }
        channel.now_playing(wanted);
        Ok(())
    }
}
