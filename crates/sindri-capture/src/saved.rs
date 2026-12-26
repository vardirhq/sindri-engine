//! `save:` steps: progress a player already has.
//!
//! A game remembers what has been found, opened and beaten in its save, and
//! what a scene shows often turns on it. A run starts with an empty save, so
//! without this a picture of anywhere past the opening shows a world nobody
//! would ever see. A `save:` step plays nothing: written before any step that
//! does, it is there when the first script starts.

use sindri_core::SaveValue;
use sindri_platform::MemorySaves;

use crate::ProjectPlayer;

/// Reads a `save:` step's `<name>=<value>`: `true` or `false` is a flag, a
/// number a number, and anything else text, as `Save.set_flag`,
/// `Save.set_number` and `Save.set_text` would have kept it.
///
/// # Errors
/// No `=`, or no name before it.
pub fn parse_save(text: &str) -> Result<(String, SaveValue), String> {
    let (name, value) = text
        .split_once('=')
        .filter(|(name, _)| !name.is_empty())
        .ok_or_else(|| format!("save:{text}: write save:<name>=<true, false, a number or text>"))?;
    let value = match value {
        "true" => SaveValue::Flag(true),
        "false" => SaveValue::Flag(false),
        _ => match value.parse::<f64>() {
            Ok(number) if number.is_finite() => SaveValue::Number(number),
            _ => SaveValue::Text(value.to_owned()),
        },
    };
    Ok((name.to_owned(), value))
}

impl ProjectPlayer {
    /// Adds one value to the save, beside what is already there, without
    /// playing a step.
    pub fn remember(&mut self, name: String, value: SaveValue) {
        let mut document = self.session.saves().to_document();
        document.values.insert(name, value);
        self.session
            .keep_saves_in(Box::new(MemorySaves::holding(document)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_saved_value_is_the_kind_a_script_would_have_kept() {
        let read = |text: &str| parse_save(text).unwrap();
        assert_eq!(read("found_dash=true").1, SaveValue::Flag(true));
        assert_eq!(read("volume=0.5").1, SaveValue::Number(0.5));
        assert_eq!(
            read("return=title.scene"),
            (
                "return".to_owned(),
                SaveValue::Text("title.scene".to_owned())
            )
        );
        assert_eq!(read("name=nan").1, SaveValue::Text("nan".to_owned()));
        assert!(parse_save("found_dash").is_err());
        assert!(parse_save("=true").is_err());
    }
}
