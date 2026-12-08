//! CSS's positioning: `top`, `right`, `bottom`, `left` and `inset`, which
//! place an `absolute` element inside its parent's padding box, and
//! `transform: translate()`, which moves an element after layout. Both go to
//! its `sindri.ui.box`, which is added if it is missing. A percentage is kept
//! as a share and resolved in layout, against the parent's padding box for
//! an inset and the element's own size for a translation, as CSS resolves
//! them.

use sindri_core::{EntityId, World};
use weave::Viewport;

use crate::computed::Length;
use crate::{ApplyError, box_model, invalid};

const SIDES: [&str; 4] = ["top", "right", "bottom", "left"];

/// Applies `property` if it places an element, answering whether it did.
pub(crate) fn apply(
    world: &mut World,
    entity: EntityId,
    id: &str,
    property: &str,
    value: &str,
    viewport: Viewport,
) -> Result<bool, ApplyError> {
    let refuse = || invalid(id, property, value);
    if let Some(side) = SIDES.iter().position(|side| *side == property) {
        let inset = side_length(value, viewport).ok_or_else(refuse)?;
        set_inset(world, entity, side, inset);
        return Ok(true);
    }
    match property {
        "inset" => {
            let words = weave::shorthand::words(value);
            let read: Option<Vec<Option<[f32; 2]>>> = words
                .iter()
                .map(|word| side_length(word, viewport))
                .collect();
            let read = read.ok_or_else(refuse)?;
            let sides = match read.as_slice() {
                [all] => [*all; 4],
                [vertical, horizontal] => [*vertical, *horizontal, *vertical, *horizontal],
                [top, horizontal, bottom] => [*top, *horizontal, *bottom, *horizontal],
                [top, right, bottom, left] => [*top, *right, *bottom, *left],
                _ => return Err(refuse()),
            };
            for (side, inset) in sides.into_iter().enumerate() {
                set_inset(world, entity, side, inset);
            }
        }
        "transform" => {
            let moved = translate(value.trim(), viewport).ok_or_else(refuse)?;
            box_model::set_field(world, entity, "translate", serde_json::json!(moved));
        }
        _ => return Ok(false),
    }
    Ok(true)
}

/// One inset, `[length, share]`, or `None` inside for `auto`.
fn side_length(value: &str, viewport: Viewport) -> Option<Option<[f32; 2]>> {
    if value.trim() == "auto" {
        return Some(None);
    }
    length_and_share(value, viewport).map(Some)
}

/// A length as overlay units and a share of what its percentage is of.
fn length_and_share(value: &str, viewport: Viewport) -> Option<[f32; 2]> {
    match Length::parse(value)? {
        Length::Percent(percent) => Some([0.0, percent / 100.0]),
        length => Some([length.resolve(viewport, None)?, 0.0]),
    }
}

fn set_inset(world: &mut World, entity: EntityId, side: usize, inset: Option<[f32; 2]>) {
    let current = world
        .get(entity)
        .and_then(|data| data.components.get("sindri.ui.box"))
        .and_then(|payload| payload.get("inset"))
        .and_then(serde_json::Value::as_array)
        .cloned();
    let mut sides = current.unwrap_or_default();
    sides.resize(4, serde_json::Value::Null);
    sides[side] = serde_json::json!(inset);
    box_model::set_field(world, entity, "inset", sides.into());
}

/// `none`, or the translations a transform list makes, added together:
/// `[[across, share], [down, share]]`. Other transforms are refused.
fn translate(value: &str, viewport: Viewport) -> Option<[[f32; 2]; 2]> {
    let mut moved = [[0.0_f32; 2]; 2];
    if value == "none" {
        return Some(moved);
    }
    for part in weave::shorthand::words(value) {
        let (name, rest) = part.split_once('(')?;
        let arguments: Vec<&str> = rest.strip_suffix(')')?.split(',').map(str::trim).collect();
        let (across, down) = match (name.trim(), arguments.as_slice()) {
            ("translate", [x]) => (Some(*x), None),
            ("translate", [x, y]) => (Some(*x), Some(*y)),
            ("translateX", [x]) => (Some(*x), None),
            ("translateY", [y]) => (None, Some(*y)),
            _ => return None,
        };
        for (axis, given) in [across, down].into_iter().enumerate() {
            if let Some(given) = given {
                let [length, share] = length_and_share(given, viewport)?;
                moved[axis][0] += length;
                moved[axis][1] += share;
            }
        }
    }
    Some(moved)
}

#[cfg(test)]
mod tests {
    use super::translate;
    use weave::Viewport;

    #[test]
    fn translations_keep_their_percentages_as_shares() {
        let viewport = Viewport {
            width: 1280.0,
            height: 720.0,
        };
        assert_eq!(
            translate("translateX(-50%)", viewport),
            Some([[0.0, -0.5], [0.0, 0.0]])
        );
        let both = translate("translate(-50%, 36px)", viewport).expect("a translation");
        assert!((both[1][0] - 0.1).abs() < 1e-6);
        assert_eq!(translate("rotate(10deg)", viewport), None);
    }
}
