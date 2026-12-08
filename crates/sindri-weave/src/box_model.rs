//! `margin` and `padding`, written to the element's `sindri.ui.box`.
//!
//! The language expands `padding: 4px 8px` into its four longhands, so what
//! reaches here is nearly always one side at a time. A shorthand built from
//! `var()` could not be split until it was substituted, and arrives whole.
//!
//! As in CSS, a percentage on any side is of the containing element's content
//! width — the vertical sides too, which is CSS's rule and keeps a box's
//! padding even when only one side is written as a percentage.

use sindri_core::{EntityId, World};
use weave::Viewport;

use crate::computed::Length;
use crate::{ApplyError, invalid};

const BOX: &str = "sindri.ui.box";
const SIDES: [&str; 4] = ["top", "right", "bottom", "left"];

/// Applies `property` if it is a margin or padding, answering whether it was.
pub(crate) fn apply(
    world: &mut World,
    entity: EntityId,
    id: &str,
    property: &str,
    value: &str,
    viewport: Viewport,
) -> Result<bool, ApplyError> {
    if property == "box-sizing" {
        let content = match value.trim() {
            "content-box" => true,
            "border-box" => false,
            _ => return Err(invalid(id, property, value)),
        };
        set_field(world, entity, "content_box", content.into());
        return Ok(true);
    }
    let Some((field, side)) = sided(property) else {
        return Ok(false);
    };
    let basis = containing_width(world, entity, viewport);
    // `auto` is a margin's only: it takes free room in layout, and none here.
    let resolve = |text: &str| {
        if field == "margin" && text.trim() == "auto" {
            return Ok((0.0, true));
        }
        Length::parse(text)
            .and_then(|length| length.resolve(viewport, Some(basis)))
            .filter(|resolved| field == "margin" || *resolved >= 0.0)
            .map(|resolved| (resolved, false))
            .ok_or_else(|| invalid(id, property, value))
    };
    let sides: Vec<(usize, &str)> = match side {
        Some(index) => vec![(index, value)],
        None => weave::shorthand::split_sides(value)
            .ok_or_else(|| invalid(id, property, value))?
            .into_iter()
            .enumerate()
            .collect(),
    };
    for (index, text) in sides {
        let (resolved, auto) = resolve(text)?;
        set_side(world, entity, field, index, resolved);
        if field == "margin" {
            set_flag(world, entity, "auto_margin", index, auto);
        }
    }
    Ok(true)
}

/// Sets one side of a four-sided flag field, `auto_margin`.
fn set_flag(world: &mut World, entity: EntityId, field: &str, index: usize, value: bool) {
    let Some(object) = box_of(world, entity) else {
        return;
    };
    let flags = object
        .entry(field.to_owned())
        .or_insert_with(|| serde_json::json!([false, false, false, false]));
    if let Some(array) = flags.as_array_mut() {
        array.resize(4, false.into());
        array[index] = value.into();
    }
}

/// Which of an element's lengths its sizing wrote this pass, across and
/// down: its size, minimum and maximum, each as a length rather than a
/// share of its parent, which layout resolves.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Sized {
    pub size: [bool; 2],
    pub min: [bool; 2],
    pub max: [bool; 2],
}

/// CSS's `box-sizing: content-box`: a width or height given as a length
/// sizes the content, so the element is that and its padding and border.
/// Run once the element's padding and border are written; a share of the
/// parent is grown in layout instead.
pub(crate) fn content_box(world: &mut World, entity: EntityId, sized: Sized) {
    let is_content = world
        .get(entity)
        .and_then(|data| data.components.get(BOX))
        .and_then(|payload| payload.get("content_box"))
        .and_then(serde_json::Value::as_bool)
        == Some(true);
    if !is_content {
        return;
    }
    let inset = padding(world, entity);
    let grow = [inset[1] + inset[3], inset[0] + inset[2]];
    for (axis, grow) in grow.into_iter().enumerate() {
        if sized.min[axis] {
            add_axis(world, entity, "min_size", axis, grow);
        }
        if sized.max[axis] {
            add_axis(world, entity, "max_size", axis, grow);
        }
        if !sized.size[axis] {
            continue;
        }
        let Some(data) = world.get_mut(entity) else {
            return;
        };
        if let Some(transform) = data.transform_3d.as_mut() {
            transform.scale[axis] += grow;
        }
        if let Some(bound) = data
            .components
            .get_mut("sindri.ui.text")
            .and_then(|text| text.get_mut("bounds"))
            .and_then(|bounds| bounds.get_mut(axis))
            && let Some(value) = bound.as_f64()
        {
            *bound = serde_json::json!(value + f64::from(grow));
        }
    }
}

fn add_axis(world: &mut World, entity: EntityId, field: &str, axis: usize, grow: f32) {
    let current = world
        .get(entity)
        .and_then(|data| data.components.get(BOX))
        .and_then(|payload| payload.get(field))
        .and_then(|pair| pair.get(axis))
        .and_then(serde_json::Value::as_f64)
        .unwrap_or(0.0);
    #[allow(clippy::cast_possible_truncation)]
    set_axis(world, entity, field, axis, current as f32 + grow);
}

/// How far inside the element's edge its content starts, top, right,
/// bottom, left, in overlay units: its border and then its padding.
pub(crate) fn padding(world: &World, entity: EntityId) -> [f32; 4] {
    let mut sides = [0.0; 4];
    for field in ["padding", "border"] {
        let Some(stored) = world
            .get(entity)
            .and_then(|data| data.components.get(BOX))
            .and_then(|payload| payload.get(field))
            .and_then(serde_json::Value::as_array)
        else {
            continue;
        };
        for (side, value) in sides.iter_mut().zip(stored) {
            #[allow(clippy::cast_possible_truncation)]
            let read = value.as_f64().unwrap_or(0.0) as f32;
            *side += read.max(0.0);
        }
    }
    sides
}

/// Which box field and side a property writes: `padding-left` is padding's
/// fourth side, and a bare `padding` is all of them.
fn sided(property: &str) -> Option<(&'static str, Option<usize>)> {
    for field in ["margin", "padding"] {
        let Some(rest) = property.strip_prefix(field) else {
            continue;
        };
        if rest.is_empty() {
            return Some((field, None));
        }
        let side = rest.strip_prefix('-')?;
        return SIDES
            .iter()
            .position(|name| *name == side)
            .map(|index| (field, Some(index)));
    }
    None
}

/// The width a percentage is of: the parent's, inside its padding, or the
/// screen's for an element with no parent.
fn containing_width(world: &World, entity: EntityId, viewport: Viewport) -> f32 {
    let Some(parent) = world.get(entity).and_then(|data| data.parent) else {
        return 2.0 * viewport.width / viewport.height.max(1.0);
    };
    let width = world
        .get(parent)
        .and_then(|data| data.transform_3d)
        .unwrap_or_default()
        .scale_2d()[0]
        .abs();
    let inset = padding(world, parent);
    (width - inset[1] - inset[3]).max(0.0)
}

/// The element's box, added with nothing set if it has none.
fn box_of(
    world: &mut World,
    entity: EntityId,
) -> Option<&mut serde_json::Map<String, serde_json::Value>> {
    world
        .get_mut(entity)?
        .components
        .entry(BOX.to_owned())
        .or_insert_with(|| serde_json::json!({}))
        .as_object_mut()
}

/// Writes one of the box's fields, adding the box if it is missing.
pub(crate) fn set_field(
    world: &mut World,
    entity: EntityId,
    field: &str,
    value: serde_json::Value,
) {
    if let Some(object) = box_of(world, entity) {
        object.insert(field.to_owned(), value);
    }
}

/// Marks whether the element fits its content on `axis`.
pub(crate) fn set_fit(world: &mut World, entity: EntityId, axis: usize, fits: bool) {
    let Some(object) = box_of(world, entity) else {
        return;
    };
    let pair = object
        .entry("fit_content".to_owned())
        .or_insert_with(|| serde_json::json!([false, false]));
    if let Some(array) = pair.as_array_mut() {
        array.resize(2, false.into());
        array[axis] = fits.into();
    }
}

/// Writes one axis of a pair field, `min_size` or `max_size`.
pub(crate) fn set_axis(world: &mut World, entity: EntityId, field: &str, axis: usize, value: f32) {
    set_entry(world, entity, field, 2, axis, value);
}

/// The length a `flex-basis` percentage is of: the parent's content along
/// its layout's direction, a column's by default.
pub(crate) fn containing_main(world: &World, entity: EntityId, viewport: Viewport) -> f32 {
    let Some(parent) = world.get(entity).and_then(|data| data.parent) else {
        return 2.0 * viewport.width / viewport.height.max(1.0);
    };
    let Some(data) = world.get(parent) else {
        return 0.0;
    };
    let row = data
        .components
        .get("sindri.ui.layout")
        .and_then(|layout| layout.get("direction"))
        .and_then(serde_json::Value::as_str)
        == Some("row");
    let size = data.transform_3d.unwrap_or_default().scale_2d();
    let inset = padding(world, parent);
    if row {
        (size[0].abs() - inset[1] - inset[3]).max(0.0)
    } else {
        (size[1].abs() - inset[0] - inset[2]).max(0.0)
    }
}

pub(crate) fn set_side(world: &mut World, entity: EntityId, field: &str, index: usize, value: f32) {
    set_entry(world, entity, field, 4, index, value);
}

/// Writes one entry of an array field of `length` numbers.
fn set_entry(
    world: &mut World,
    entity: EntityId,
    field: &str,
    length: usize,
    index: usize,
    value: f32,
) {
    let Some(object) = box_of(world, entity) else {
        return;
    };
    let entries = object
        .entry(field.to_owned())
        .or_insert_with(|| serde_json::Value::Array(vec![0.0.into(); length]));
    if let Some(array) = entries.as_array_mut() {
        array.resize(length, 0.0.into());
        array[index] = value.into();
    }
}

#[cfg(test)]
mod tests {
    use super::sided;

    #[test]
    fn longhands_name_their_side_and_shorthands_every_side() {
        assert_eq!(sided("padding-left"), Some(("padding", Some(3))));
        assert_eq!(sided("margin-top"), Some(("margin", Some(0))));
        assert_eq!(sided("margin"), Some(("margin", None)));
        assert_eq!(sided("padding-middle"), None);
        assert_eq!(sided("paddings"), None);
        assert_eq!(sided("width"), None);
    }
}
