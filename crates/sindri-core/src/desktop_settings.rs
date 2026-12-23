//! How a project presents itself as a desktop program.

use serde::{Deserialize, Serialize};

/// The `[desktop]` table of `sindri.toml`: read by the player that opens the
/// window and by the export that packages it, so the two cannot disagree.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct DesktopSettings {
    /// A square PNG, relative to the project: the window's icon, and the
    /// program's own on Windows.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    /// The window's size when it opens, in logical pixels.
    pub width: u32,
    pub height: u32,
    /// Whether it opens covering the whole screen.
    pub fullscreen: bool,
}

impl Default for DesktopSettings {
    fn default() -> Self {
        Self {
            icon: None,
            width: 1280,
            height: 720,
            fullscreen: false,
        }
    }
}

impl DesktopSettings {
    /// What is wrong with the settings, if anything is.
    ///
    /// # Errors
    /// A window too small to be one, or larger than any screen.
    pub fn check(&self) -> Result<(), String> {
        for (name, value) in [("width", self.width), ("height", self.height)] {
            if !(64..=16384).contains(&value) {
                return Err(format!(
                    "[desktop] {name} is {value}, and a window is 64 to 16384 pixels"
                ));
            }
        }
        Ok(())
    }
}
