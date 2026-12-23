//! How a project presents itself as an Android app.

use serde::{Deserialize, Serialize};

/// Which way up a phone shows the game.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Orientation {
    #[default]
    Landscape,
    Portrait,
    /// However the phone is held.
    Any,
}

/// The `[android]` table of `sindri.toml`, read by the export that packages it.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct AndroidSettings {
    /// What the system knows the app by, as `com.example.my_game`. Two games
    /// with one ID cannot both be installed, and a game that changes its ID is
    /// another game. Made from the project's name when it is not given.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// Counts up with each update: a phone refuses to go back to a lower one.
    pub version: u32,
    pub orientation: Orientation,
}

impl Default for AndroidSettings {
    fn default() -> Self {
        Self {
            id: None,
            version: 1,
            orientation: Orientation::default(),
        }
    }
}

impl AndroidSettings {
    /// The app's ID: the one given, or one made from the project's `name`.
    #[must_use]
    pub fn app_id(&self, name: &str) -> String {
        if let Some(id) = &self.id {
            return id.clone();
        }
        let words: Vec<String> = name
            .to_lowercase()
            .split(|c: char| !c.is_ascii_alphanumeric())
            .filter(|word| !word.is_empty())
            .map(str::to_owned)
            .collect();
        // A part starts with a letter, which a game's name need not. A name
        // with nothing an ID can hold is told from others by a sum of it.
        let mut part = words.join("_");
        if part.is_empty() {
            let sum = name.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |sum, byte| {
                (sum ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
            });
            part = format!("{sum:x}");
        }
        part.truncate(60);
        format!("sindri.game.g_{part}")
    }

    /// What is wrong with the settings, if anything is.
    ///
    /// # Errors
    /// An ID or a version Android would not install.
    pub fn check(&self) -> Result<(), String> {
        if let Some(id) = &self.id {
            let part = |part: &str| {
                part.starts_with(|c: char| c.is_ascii_alphabetic())
                    && part.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
            };
            if id.split('.').count() < 2 || !id.split('.').all(part) || id.len() > 120 {
                return Err(format!(
                    "[android] id is \"{id}\", and an app's ID is two or more parts \
                     between dots, each a letter and then letters, digits or _"
                ));
            }
        }
        if self.version == 0 || self.version > 2_100_000_000 {
            return Err(format!(
                "[android] version is {}, and it counts up from 1",
                self.version
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_id_is_made_from_any_name_and_a_given_one_is_checked() {
        let id = |name| AndroidSettings::default().app_id(name);
        assert_eq!(id("Low Tide!"), "sindri.game.g_low_tide");
        assert_eq!(id("2048"), "sindri.game.g_2048");
        for name in ["Low Tide!", "2048", "漂流", ""] {
            let given = AndroidSettings {
                id: Some(id(name)),
                ..AndroidSettings::default()
            };
            assert_eq!(given.check(), Ok(()), "{name}");
        }
        for wrong in ["game", "com.2048", "com.my-game", "com..x", ""] {
            let given = AndroidSettings {
                id: Some(wrong.to_owned()),
                ..AndroidSettings::default()
            };
            assert!(given.check().is_err(), "{wrong}");
        }
    }
}
