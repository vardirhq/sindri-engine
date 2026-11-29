//! Text properties, written to the element's `sindri.ui.text`.
//!
//! Every one of them inherits, as in CSS (`weave::INHERITED`), so a panel's
//! `color` or `font-size` reaches the words inside it.

use sindri_core::{EntityId, World};
use weave::Viewport;

use crate::{ApplyError, color, invalid, length, set_component_field};

const TEXT: &str = "sindri.ui.text";

/// `sindri.ui.text`'s own default size, for a multiple of a size never set.
const DEFAULT_FONT_SIZE: f64 = 0.0667;

/// Applies `property` if it is a text property, answering whether it was.
pub(crate) fn apply(
    world: &mut World,
    entity: EntityId,
    id: &str,
    property: &str,
    value: &str,
    viewport: Viewport,
) -> Result<bool, ApplyError> {
    let refuse = || invalid(id, property, value);
    let (field, stored) = match property {
        "color" => {
            let resolved = color(value).ok_or_else(refuse)?;
            ("color", serde_json::json!(resolved))
        }
        // As CSS reads it: `normal` is the font's own, stored as zero, and a
        // plain number is a multiple of the font size, which declarations
        // apply in name order, so `font-size` is already written.
        "line-height" if value.trim() == "normal" => ("line_height", 0.0.into()),
        "line-height" if value.trim().parse::<f32>().is_ok() => {
            let factor = value.trim().parse::<f32>().map_err(|_| refuse())?;
            if !factor.is_finite() || factor < 0.0 {
                return Err(refuse());
            }
            let size = world
                .get(entity)
                .and_then(|data| data.components.get(TEXT))
                .and_then(|text| text.get("font_size"))
                .and_then(serde_json::Value::as_f64)
                .unwrap_or(DEFAULT_FONT_SIZE);
            #[allow(clippy::cast_possible_truncation)]
            let line = (size as f32) * factor;
            ("line_height", line.into())
        }
        "font-size" | "line-height" | "letter-spacing" => {
            let resolved = length(value, viewport).ok_or_else(refuse)?;
            let field = match property {
                "font-size" => "font_size",
                "line-height" => "line_height",
                _ => "letter_spacing",
            };
            (field, resolved.into())
        }
        "text-align" => {
            let stored = match value.trim() {
                "start" | "left" => "left",
                "center" => "center",
                "end" | "right" => "right",
                "justify" => "justify",
                _ => return Err(refuse()),
            };
            ("line_align", stored.into())
        }
        "text-wrap" => {
            let stored = match value.trim() {
                "none" | "nowrap" => "none",
                "wrap" | "word" => "word",
                "glyph" => "glyph",
                _ => return Err(refuse()),
            };
            ("wrap", stored.into())
        }
        "text-transform" => {
            let stored = match value.trim() {
                "none" => "as_written",
                "uppercase" => "upper",
                "lowercase" => "lower",
                _ => return Err(refuse()),
            };
            ("case", stored.into())
        }
        // Any CSS weight: the font's bold face from 600, as a family with
        // only regular and bold faces is matched in a browser.
        "font-weight" => {
            let weight = weave::font_weight(value).ok_or_else(refuse)?;
            ("bold", (weight >= 600).into())
        }
        // The face's own italic, asked of the font as `font-weight` asks for
        // its bold. `oblique` is not offered: there is no slanted fallback.
        "font-style" => {
            let italic = match value.trim() {
                "normal" => false,
                "italic" => true,
                _ => return Err(refuse()),
            };
            ("italic", italic.into())
        }
        _ => return Ok(false),
    };
    set_component_field(world, entity, TEXT, field, stored);
    Ok(true)
}
