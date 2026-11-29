//! CSS borders: a width, a style and a colour per side.
//!
//! The language expands `border`, `border-top`, `border-width` and the rest
//! into per-side longhands; a value built from `var()` arrives whole and is
//! expanded here once it is substituted. A border is drawn by the element's
//! `sindri.ui.shape` (`border`, `border_colors`) and takes room inside its
//! `sindri.ui.box` (`border`), so its children start inside it, as in CSS.
//!
//! A side whose style is `none` or `hidden` has no width, as CSS computes it.
//! A width with no style anywhere is drawn solid, which is the one place this
//! is kinder than CSS: Weave stylesheets wrote `border-width` alone before
//! styles existed, and a border declared on its own is meant to be seen.

use std::collections::BTreeMap;

use sindri_core::{EntityId, World};
use weave::Viewport;

use crate::{ApplyError, box_model, color, invalid, length};

const SHAPE: &str = "sindri.ui.shape";
const SIDES: [&str; 4] = ["top", "right", "bottom", "left"];

/// Expands border shorthands that could not be split before substitution,
/// gives each side the width its style says, and resolves `currentcolor`
/// to the element's text colour.
pub(crate) fn prepare(declarations: &mut BTreeMap<String, String>) {
    let whole: Vec<(String, String)> = declarations
        .iter()
        .filter(|(property, _)| is_shorthand(property))
        .map(|(property, value)| (property.clone(), value.clone()))
        .collect();
    for (property, value) in whole {
        declarations.remove(&property);
        if let Some(longhands) = weave::shorthand::expand(&property, &value) {
            for (longhand, value) in longhands {
                declarations.insert(longhand.to_owned(), value);
            }
        }
    }
    for side in SIDES {
        let style = format!("border-{side}-style");
        let width = format!("border-{side}-width");
        match declarations.remove(&style).as_deref().map(str::trim) {
            Some("none" | "hidden") if declarations.contains_key(&width) => {
                declarations.insert(width, "0".to_owned());
            }
            Some("none" | "hidden") | None => {}
            Some(_) => {
                declarations
                    .entry(width)
                    .or_insert_with(|| "medium".to_owned());
            }
        }
        let colour = format!("border-{side}-color");
        if declarations
            .get(&colour)
            .is_some_and(|value| value.trim().eq_ignore_ascii_case("currentcolor"))
        {
            match declarations.get("color").cloned() {
                Some(text) => declarations.insert(colour, text),
                None => declarations.remove(&colour),
            };
        }
    }
}

fn is_shorthand(property: &str) -> bool {
    matches!(
        property,
        "border"
            | "border-top"
            | "border-right"
            | "border-bottom"
            | "border-left"
            | "border-width"
            | "border-color"
            | "border-style"
    )
}

/// Applies `property` if it is a border width or colour, answering whether
/// it was.
pub(crate) fn apply(
    world: &mut World,
    entity: EntityId,
    id: &str,
    property: &str,
    value: &str,
    viewport: Viewport,
) -> Result<bool, ApplyError> {
    let Some(rest) = property.strip_prefix("border-") else {
        return Ok(false);
    };
    let Some((side, part)) = rest.split_once('-') else {
        return Ok(false);
    };
    let Some(index) = SIDES.iter().position(|name| *name == side) else {
        return Ok(false);
    };
    match part {
        "width" => {
            let units = width(value, viewport).ok_or_else(|| invalid(id, property, value))?;
            set_side(world, entity, "border", index, units.into());
            box_model::set_side(world, entity, "border", index, units);
        }
        "color" => {
            let resolved = color(value).ok_or_else(|| invalid(id, property, value))?;
            set_side(
                world,
                entity,
                "border_colors",
                index,
                serde_json::json!(resolved),
            );
        }
        // Read by `prepare`, which turns a style into a width.
        "style" => {}
        _ => return Ok(false),
    }
    Ok(true)
}

/// A border width in overlay units: a length, or CSS's three keywords.
fn width(value: &str, viewport: Viewport) -> Option<f32> {
    let pixels = |pixels: f32| length(&format!("{pixels}px"), viewport);
    let units = match value.trim() {
        "thin" => pixels(1.0)?,
        "medium" => pixels(3.0)?,
        "thick" => pixels(5.0)?,
        other if other.ends_with('%') => return None,
        other => length(other, viewport)?,
    };
    (units >= 0.0).then_some(units)
}

/// Writes one side of the shape's `border` or `border_colors`, filling the
/// others with what draws as before: no width, or the shape's stroke.
fn set_side(
    world: &mut World,
    entity: EntityId,
    field: &str,
    index: usize,
    value: serde_json::Value,
) {
    let Some(shape) = world
        .get_mut(entity)
        .and_then(|data| data.components.get_mut(SHAPE))
        .and_then(serde_json::Value::as_object_mut)
    else {
        return;
    };
    let fill = if field == "border" {
        serde_json::json!(0.0)
    } else {
        shape
            .get("stroke")
            .cloned()
            .unwrap_or_else(|| serde_json::json!([0.0, 0.0, 0.0, 0.0]))
    };
    let entries = shape
        .entry(field.to_owned())
        .or_insert_with(|| serde_json::Value::Array(Vec::new()));
    let mut uniform = None;
    if let Some(array) = entries.as_array_mut() {
        array.resize(4, fill);
        array[index] = value;
        if array.iter().all(|side| *side == array[0]) {
            uniform = Some(array[0].clone());
        }
    }
    // One colour all round is the shape's stroke too, which is what
    // everything that reads a shape's outline colour reads.
    if field == "border_colors"
        && let Some(colour) = uniform
    {
        shape.insert("stroke".to_owned(), colour);
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::prepare;

    fn prepared(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
        let mut declarations = pairs
            .iter()
            .map(|(property, value)| ((*property).to_owned(), (*value).to_owned()))
            .collect();
        prepare(&mut declarations);
        declarations
    }

    #[test]
    fn a_style_of_none_takes_the_width_away() {
        let declarations = prepared(&[("border-top-width", "2px"), ("border-top-style", "none")]);
        assert_eq!(declarations["border-top-width"], "0");
        assert!(!declarations.contains_key("border-top-style"));
    }

    #[test]
    fn a_style_alone_draws_a_medium_border() {
        let declarations = prepared(&[("border-left-style", "solid")]);
        assert_eq!(declarations["border-left-width"], "medium");
    }

    #[test]
    fn a_substituted_shorthand_is_expanded_and_current_color_is_the_text() {
        let declarations = prepared(&[("border", "1px solid currentcolor"), ("color", "#fff")]);
        assert_eq!(declarations["border-bottom-width"], "1px");
        assert_eq!(declarations["border-right-color"], "#fff");
    }
}
