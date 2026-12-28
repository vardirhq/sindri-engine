//! The scripts of a scene that has been left.
//!
//! Leaving a scene switches it off, and going back finds it as it was: that
//! has to hold for what its scripts remember as much as for where its entities
//! stand, or a pause screen would start the fight behind it over. So their
//! instances are set aside with the scene, out of reach of events and calls,
//! and taken up again when it is played.
//!
//! This is about scenes only. An entity a script switches off by itself is
//! still forgotten, and starts afresh when it is switched on.

use std::collections::BTreeSet;

use sindri_core::{EntityId, World};

use super::{ScriptSlot, Scripts};

impl Scripts {
    /// Sets aside every running script under `root`, the root of a scene that
    /// has just been switched off, until it is switched on again.
    ///
    /// An entity that was itself switched off, or is under one that was, is
    /// not set aside: it would not be running if the scene were still played.
    pub fn set_aside(&mut self, world: &World, root: EntityId) {
        let leaving: Vec<ScriptSlot> = self
            .running
            .keys()
            .filter(|slot| is_on_under(world, slot.entity, root))
            .cloned()
            .collect();
        for slot in leaving {
            if let Some(running) = self.running.remove(&slot) {
                self.waiting.insert(slot, running);
            }
        }
    }

    /// Takes up the scripts whose scene is being played again, and forgets
    /// those whose entities have gone. Answers which are still waiting.
    pub(super) fn take_up(&mut self, world: &World) -> BTreeSet<ScriptSlot> {
        for (slot, mut running) in std::mem::take(&mut self.waiting) {
            if world.get(slot.entity).is_none() {
                continue;
            }
            if !world.is_active(slot.entity) {
                self.waiting.insert(slot, running);
                continue;
            }
            // What another scene's script set on it while it waited.
            for (field, value) in self.starting.remove(&slot).unwrap_or_default() {
                // Refused only for a field it does not have, and one that is
                // not declared was never recorded.
                let _ = running.instance.set_field(&field, value);
            }
            self.running.insert(slot, running);
        }
        self.waiting.keys().cloned().collect()
    }
}

/// Whether `entity` is somewhere under `root`, with nothing between the two
/// switched off.
fn is_on_under(world: &World, entity: EntityId, root: EntityId) -> bool {
    let mut cursor = Some(entity);
    while let Some(current) = cursor {
        if current == root {
            return true;
        }
        let Some(data) = world.get(current) else {
            return false;
        };
        if data.disabled {
            return false;
        }
        cursor = data.parent;
    }
    false
}
