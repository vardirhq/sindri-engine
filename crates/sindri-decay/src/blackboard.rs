//! The numbers scripts leave for each other.
//!
//! Runtime state, held beside the world exactly as script instances are, and
//! for the same reason: what a game has counted halfway through a run is not
//! something a scene should be saved with.

use std::collections::BTreeMap;

use sindri_scene::WorldLine;

/// A script drawing in a loop it never meant to is not worth a frame's memory.
const MOST_LINES: usize = 20_000;

/// The board entry a host says here whether the game can close itself, for
/// `Game.can_quit`: a window can, and a page in a browser cannot.
pub const CAN_QUIT_BOARD: &str = "sindri.game.can_quit";
/// The board entry `Game.quit()` asks in, zero once the host has heard it.
pub const QUIT_REQUEST_BOARD: &str = "sindri.game.quit";

/// A name-to-number board every script in a world can read and write.
#[derive(Clone, Debug, Default)]
pub struct Blackboard {
    notes: BTreeMap<String, f64>,
    signals: BTreeMap<(u64, String), f64>,
    /// What scripts drew to show what they are thinking, this step.
    lines: Vec<WorldLine>,
    /// The named parts scripts have reached, which a part reference names.
    pub(crate) parts: crate::host::PartRefs,
    /// Who is called what, so that `World.find` need not ask everybody.
    pub(crate) names: crate::host::Names,
}

impl Blackboard {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The number left under a name, or `fallback` when nothing has been.
    #[must_use]
    pub fn get(&self, name: &str, fallback: f64) -> f64 {
        self.notes.get(name).copied().unwrap_or(fallback)
    }

    pub fn set(&mut self, name: impl Into<String>, value: f64) {
        self.notes.insert(name.into(), value);
    }

    /// [`Self::set`] for a name that is most likely there already.
    pub(crate) fn write(&mut self, name: &str, value: f64) {
        if let Some(note) = self.notes.get_mut(name) {
            *note = value;
        } else {
            self.notes.insert(name.to_owned(), value);
        }
    }

    /// Adds a numeric signal addressed to one live entity.
    pub fn send_signal(&mut self, entity: u64, name: impl Into<String>, value: f64) {
        *self.signals.entry((entity, name.into())).or_default() += value;
    }

    /// Takes the accumulated signal for one entity, leaving zero behind.
    pub fn take_signal(&mut self, entity: u64, name: &str) -> f64 {
        self.signals
            .remove(&(entity, name.to_owned()))
            .unwrap_or_default()
    }

    pub(crate) fn retain_signals(&mut self, mut keep: impl FnMut(u64) -> bool) {
        self.signals.retain(|(entity, _), _| keep(*entity));
    }

    /// Whether anything has been left under a name.
    #[must_use]
    pub fn has(&self, name: &str) -> bool {
        self.notes.contains_key(name)
    }

    /// Everything on the board, for a host that wants to show it.
    pub fn notes(&self) -> impl Iterator<Item = (&str, f64)> {
        self.notes
            .iter()
            .map(|(name, value)| (name.as_str(), *value))
    }

    /// The lines scripts drew in the last step, for a host to draw over it.
    #[must_use]
    pub fn lines(&self) -> &[WorldLine] {
        &self.lines
    }

    pub(crate) fn draw_line(&mut self, line: WorldLine) {
        if self.lines.len() < MOST_LINES {
            self.lines.push(line);
        }
    }

    /// Wipes the last step's lines, as the next begins, and forgets who is
    /// called what: the host may have given something another name since.
    pub(crate) fn begin_step(&mut self) {
        self.lines.clear();
        self.names.forget();
    }

    pub fn clear(&mut self) {
        self.lines.clear();
        self.notes.clear();
        self.signals.clear();
    }
}
