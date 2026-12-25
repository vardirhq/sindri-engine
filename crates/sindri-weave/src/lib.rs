//! Isolated bridge between the Weave language and Sindri UI.
//!
//! The proof of concept deliberately does not add Weave concepts to the engine.
//! It clones the authored [`World`], translates matching Weave declarations into
//! ordinary Sindri transforms/component payloads on that clone, and lets the
//! existing scene/render/input pipeline consume the result normally.

use std::collections::BTreeMap;

use sindri_core::{EntityId, Transform3D, World};
use thiserror::Error;
use weave::{Computed, States, Stylesheet, Viewport};

mod animation;
mod base;
mod border;
mod box_model;
mod calc;
mod colors;
mod computed;
mod flex;
mod gradient;
mod grid;
mod inspect;
mod position;
mod presenter;
mod properties;
mod shadow;
mod text;
mod transition;
mod tree;
mod undo;

pub(crate) use colors::color;

/// One sRGB-encoded byte in the renderer's linear space.
#[cfg(test)]
pub(crate) fn srgb_channel(byte: u8) -> f32 {
    colors::to_linear(f32::from(byte) / 255.0)
}
use computed::{ComputedStyle, Length};
use tree::elements;

pub use inspect::{InspectedRule, Inspection, inspect};
pub use presenter::{Presenter, pointer_states, with_focus};
pub use properties::{PROPERTIES, Property, property};
pub use transition::Transitions;
pub use undo::Undo;

/// What each element is doing right now: hovered, pressed, focused.
///
/// The host that runs input knows this and Weave does not; it is handed in
/// each time presentation is resolved, so `:hover` rules follow the pointer.
/// `:disabled` and `:checked` need no entry here: they are read from the
/// element's own components.
pub type UiStates = BTreeMap<EntityId, States>;

#[derive(Debug, Error, PartialEq)]
pub enum ApplyError {
    #[error("entity `{entity}` has invalid `{property}` value `{value}`")]
    InvalidValue {
        entity: String,
        property: String,
        value: String,
    },
}

/// A disposable, styled copy of an authored world.
#[derive(Clone, Debug)]
pub struct PresentationWorld {
    world: World,
}

impl PresentationWorld {
    pub fn resolve(
        source: &World,
        stylesheet: &Stylesheet,
        viewport: Viewport,
    ) -> Result<Self, ApplyError> {
        Self::resolve_with_states(source, stylesheet, viewport, &UiStates::new())
    }

    /// Resolves presentation for elements in the given interaction states.
    pub fn resolve_with_states(
        source: &World,
        stylesheet: &Stylesheet,
        viewport: Viewport,
        states: &UiStates,
    ) -> Result<Self, ApplyError> {
        let mut world = source.clone();
        apply(&mut world, stylesheet, viewport, states, Pass::default())?;
        Ok(Self { world })
    }

    #[must_use]
    pub const fn world(&self) -> &World {
        &self.world
    }
}

/// Each element's declarations as one stylesheet resolved them, keyed by
/// entity: what a settled world was styled with.
pub(crate) type Declared = BTreeMap<EntityId, BTreeMap<String, String>>;

/// What a styling pass does besides writing the declarations.
#[derive(Default)]
pub(crate) struct Pass<'a> {
    /// Eases values between passes, for one stylesheet by its index.
    pub transitions: Option<(&'a mut Transitions, usize)>,
    /// Saves what is about to change, so it can be put back.
    pub undo: Option<&'a mut Undo>,
    /// Records every element's declarations as what it was settled with.
    pub record: Option<&'a mut Declared>,
    /// Writes only what differs from what the world was settled with: the
    /// overlay of pointer states and transitions on a settled world.
    pub over: Option<&'a Declared>,
}

pub(crate) fn apply(
    world: &mut World,
    stylesheet: &Stylesheet,
    viewport: Viewport,
    states: &UiStates,
    mut pass: Pass<'_>,
) -> Result<(), ApplyError> {
    let tree = elements(world, states);
    let mut computed: Vec<Computed> = Vec::with_capacity(tree.nodes.len());
    for (position, node) in tree.nodes.iter().enumerate() {
        let parent = node.parent.and_then(|parent| computed.get(parent));
        let style = weave::cascade(stylesheet, &tree, position, viewport, parent);
        // Only what the property table names is applied; anything else was
        // always ignored, and the table is what the reference documents.
        let mut declarations: BTreeMap<String, String> = style
            .declarations()
            .filter(|(property, _)| properties::property(property).is_some())
            .map(|(property, value)| (property.to_owned(), value.to_owned()))
            .collect();
        computed.push(style);
        let (entity, id) = (node.entity, node.id.as_str());
        // CSS's initial line height is the font's own, which is what an
        // element nothing sets one for, and nothing it inherits from, gets.
        let is_text = world
            .get(entity)
            .is_some_and(|data| data.components.contains_key("sindri.ui.text"));
        if is_text && !declarations.contains_key("line-height") {
            declarations.insert("line-height".to_owned(), "normal".to_owned());
        }
        border::prepare(&mut declarations);
        if let Some((transitions, sheet)) = pass.transitions.as_mut() {
            transitions.ease(*sheet, entity, &mut declarations, &stylesheet.keyframes);
        }
        if let Some(record) = pass.record.as_mut() {
            record.insert(entity, declarations.clone());
        }
        if let Some(settled) = pass.over {
            let base = settled.get(&entity);
            declarations
                .retain(|property, value| base.and_then(|base| base.get(property)) != Some(value));
            if declarations.is_empty() {
                continue;
            }
        }
        if let Some(undo) = pass.undo.as_mut() {
            undo.save(world, entity, !declarations.is_empty());
        }
        let applied = ComputedStyle::from_declarations(declarations);

        // Visual lengths such as border radius are relative to the final box,
        // so settle both axes and their constraints before decoration.
        // What the element is comes first: sizing and every layout property
        // after it write to the grid or the flex line `display` chose.
        // The face `font-family` names, from the stylesheet's `@font-face`
        // rules, at the element's weight and slant: its text's font file.
        if let Some(families) = applied.get("font-family") {
            let weight = applied
                .get("font-weight")
                .and_then(weave::font_weight)
                .unwrap_or(400);
            let italic = applied.get("font-style") == Some("italic");
            if let Some(face) = weave::choose_font(&stylesheet.font_faces, families, weight, italic)
            {
                set_component_field(
                    world,
                    entity,
                    "sindri.ui.text",
                    "font",
                    face.src.clone().into(),
                );
            }
        }
        if let Some(display) = applied.get("display") {
            grid::display(world, entity, id, display)?;
        }
        let sized = apply_sizing(world, entity, id, &applied, viewport)?;
        for (property, value) in applied.into_declarations() {
            if !matches!(
                property.as_str(),
                "width"
                    | "height"
                    | "min-width"
                    | "max-width"
                    | "min-height"
                    | "max-height"
                    | "display"
            ) {
                apply_property(world, entity, id, &property, &value, viewport)?;
            }
        }
        box_model::content_box(world, entity, sized);
    }
    Ok(())
}

pub(crate) const MAX_HIERARCHY_DEPTH: usize = 64;

pub(crate) fn hierarchy_depth(world: &World, entity: EntityId) -> usize {
    let mut depth = 0;
    let mut current = entity;
    while depth < MAX_HIERARCHY_DEPTH {
        let Some(parent) = world.get(current).and_then(|data| data.parent) else {
            break;
        };
        depth += 1;
        current = parent;
    }
    depth
}

fn apply_sizing(
    world: &mut World,
    entity: EntityId,
    id: &str,
    style: &ComputedStyle,
    viewport: Viewport,
) -> Result<box_model::Sized, ApplyError> {
    // Styling text or an unrelated entity must not make it spatial or
    // normalize its authored scale. Only sizing declarations own this pass.
    if ![
        "width",
        "height",
        "min-width",
        "max-width",
        "min-height",
        "max-height",
    ]
    .iter()
    .any(|property| style.get(property).is_some())
    {
        return Ok(box_model::Sized::default());
    }
    let mut written = box_model::Sized::default();
    let viewport_size = [2.0 * viewport.width / viewport.height.max(1.0), 2.0];
    let parent = world.get(entity).and_then(|data| data.parent);
    let parent_size = parent
        .and_then(|parent| world.get(parent))
        .and_then(|data| data.transform_3d)
        .map_or(viewport_size, Transform3D::scale_2d);
    let parent_padding = parent.map_or([0.0; 4], |parent| box_model::padding(world, parent));
    let parent_content = [
        (parent_size[0].abs() - parent_padding[1] - parent_padding[3]).max(0.0),
        (parent_size[1].abs() - parent_padding[0] - parent_padding[2]).max(0.0),
    ];
    let current = world
        .get(entity)
        .and_then(|data| data.transform_3d)
        .unwrap_or_default()
        .scale_2d();
    let mut resolved = current;
    let mut sized = [false; 2];

    for axis in 0..2 {
        let (size_name, min_name, max_name) = if axis == 0 {
            ("width", "min-width", "max-width")
        } else {
            ("height", "min-height", "max-height")
        };
        let basis = parent_content[axis];
        // `auto` sizes a layout to its content, which the engine works out
        // once its children are sized; the element keeps its own size here.
        let fits = matches!(style.get(size_name), Some("auto" | "fit-content"));
        let preferred = if fits {
            None
        } else {
            dimension(style, id, size_name, viewport, basis)?
        };
        if fits || preferred.is_some() {
            set_fit_content(world, entity, axis, fits);
            set_percent(world, entity, axis, style.get(size_name));
        }
        let minimum = dimension(style, id, min_name, viewport, basis)?;
        let maximum = dimension(style, id, max_name, viewport, basis)?;
        // The layout honours the limits too, when it grows or shrinks this.
        if let Some(minimum) = minimum {
            box_model::set_axis(world, entity, "min_size", axis, minimum);
        }
        if let Some(maximum) = maximum {
            box_model::set_axis(world, entity, "max_size", axis, maximum);
        }
        let is_share = |name: &str| style.get(name).is_some_and(|value| value.contains('%'));
        written.size[axis] = preferred.is_some() && !is_share(size_name);
        written.min[axis] = minimum.is_some() && !is_share(min_name);
        written.max[axis] = maximum.is_some() && !is_share(max_name);

        let mut size = preferred.unwrap_or(current[axis].abs());
        if let Some(minimum) = minimum {
            size = size.max(minimum);
        }
        if let Some(maximum) = maximum {
            // CSS gives the minimum precedence when the constraints conflict.
            size = size.min(maximum.max(minimum.unwrap_or(0.0)));
        }
        resolved[axis] = size;
        sized[axis] = preferred.is_some();
    }

    let data = world.get_mut(entity).expect("entity came from this world");
    let transform = data.transform_3d.get_or_insert_with(Transform3D::default);
    transform.scale[0] = resolved[0];
    transform.scale[1] = resolved[1];
    // A text element's box is the element, as in CSS: the words wrap and
    // align inside the width it is given, not inside what the scene wrote.
    // A scene that never wrote `bounds` leaves it to its default, unbounded,
    // which is not the same as having no box: the field is made here, or
    // `text-wrap` on a sized element would never wrap.
    if let Some(text) = data
        .components
        .get_mut("sindri.ui.text")
        .and_then(serde_json::Value::as_object_mut)
        .filter(|_| sized.iter().any(|axis| *axis))
    {
        let bounds = text
            .entry("bounds")
            .or_insert_with(|| serde_json::json!([0.0, 0.0]));
        if bounds.as_array().is_none_or(|bounds| bounds.len() != 2) {
            *bounds = serde_json::json!([0.0, 0.0]);
        }
        if let Some(bounds) = bounds.as_array_mut() {
            for axis in (0..2).filter(|axis| sized[*axis]) {
                bounds[axis] = serde_json::json!(resolved[axis]);
            }
        }
    }
    Ok(written)
}

/// Records a size written as a share of the parent, `width: 64%`, for the
/// layout to resolve once the parent's size is known; anything else clears
/// it. A box is added only to hold a share.
fn set_percent(world: &mut World, entity: EntityId, axis: usize, value: Option<&str>) {
    let share = value
        .and_then(|value| value.trim().strip_suffix('%'))
        .and_then(|number| number.trim().parse::<f32>().ok())
        .filter(|share| share.is_finite() && *share > 0.0)
        .map(|share| share / 100.0);
    // Cleared only where a share was written before, so styling something
    // sized in pixels leaves its box as it was.
    let had_share = world
        .get(entity)
        .and_then(|data| data.components.get("sindri.ui.box"))
        .is_some_and(|own| own.get("percent_size").is_some());
    if share.is_some() || had_share {
        box_model::set_axis(world, entity, "percent_size", axis, share.unwrap_or(0.0));
    }
}

/// Marks whether an element fits its content on `axis`: a layout its
/// children, a text element its measured words. Anything else has no content
/// to fit, and is left alone.
fn set_fit_content(world: &mut World, entity: EntityId, axis: usize, fits: bool) {
    // A box that says the element is sized by its content (a scene's
    // `auto`) is overruled by a size the stylesheet gives, as in CSS.
    let boxed_fit = world
        .get(entity)
        .and_then(|data| data.components.get("sindri.ui.box"))
        .is_some_and(|own| own.get("fit_content").is_some());
    if boxed_fit {
        box_model::set_fit(world, entity, axis, fits);
    }
    if grid::set_fit_content(world, entity, axis, fits) {
        return;
    }
    let has = |name: &str| {
        world
            .get(entity)
            .is_some_and(|data| data.components.contains_key(name))
    };
    if !has("sindri.ui.layout") && has("sindri.ui.text") {
        box_model::set_fit(world, entity, axis, fits);
        return;
    }
    let Some(layout) = world
        .get_mut(entity)
        .and_then(|data| data.components.get_mut("sindri.ui.layout"))
        .and_then(serde_json::Value::as_object_mut)
    else {
        return;
    };
    let pair = layout
        .entry("fit_content".to_owned())
        .or_insert_with(|| serde_json::json!([false, false]));
    if let Some(array) = pair.as_array_mut() {
        array.resize(2, false.into());
        array[axis] = fits.into();
    }
}

fn dimension(
    style: &ComputedStyle,
    id: &str,
    property: &str,
    viewport: Viewport,
    percent_basis: f32,
) -> Result<Option<f32>, ApplyError> {
    let Some(value) = style.length(property) else {
        return Ok(None);
    };
    let resolved = value
        .map_err(|authored| invalid(id, property, authored))?
        .resolve(viewport, Some(percent_basis))
        .filter(|value| *value >= 0.0)
        .ok_or_else(|| invalid(id, property, style.get(property).unwrap_or_default()))?;
    Ok(Some(resolved))
}

fn apply_property(
    world: &mut World,
    entity: EntityId,
    id: &str,
    property: &str,
    value: &str,
    viewport: Viewport,
) -> Result<(), ApplyError> {
    if box_model::apply(world, entity, id, property, value, viewport)?
        || border::apply(world, entity, id, property, value, viewport)?
        || grid::apply(world, entity, id, property, value, viewport)?
        || flex::apply(world, entity, id, property, value, viewport)?
        || position::apply(world, entity, id, property, value, viewport)?
        || text::apply(world, entity, id, property, value, viewport)?
    {
        return Ok(());
    }
    match property {
        "width" | "height" => {
            let axis = usize::from(property == "height");
            let resolved = length(value, viewport).ok_or_else(|| invalid(id, property, value))?;
            let data = world.get_mut(entity).expect("entity came from this world");
            let transform = data.transform_3d.get_or_insert_with(Transform3D::default);
            transform.scale[axis] = resolved;
        }
        "x" | "y" => {
            let axis = usize::from(property == "y");
            let resolved = length(value, viewport).ok_or_else(|| invalid(id, property, value))?;
            let data = world.get_mut(entity).expect("entity came from this world");
            let transform = data.transform_3d.get_or_insert_with(Transform3D::default);
            transform.position[axis] = resolved;
        }
        "anchor" => {
            let stored = anchor(value).ok_or_else(|| invalid(id, property, value))?;
            let data = world.get_mut(entity).expect("entity came from this world");
            for type_name in ["sindri.ui.image", "sindri.ui.text", "sindri.ui.shape"] {
                if let Some(payload) = data.components.get_mut(type_name)
                    && let Some(object) = payload.as_object_mut()
                {
                    object.insert(
                        "anchor".to_owned(),
                        serde_json::Value::String(stored.to_owned()),
                    );
                }
            }
        }
        "background" => {
            let (fill, gradient) = match gradient::background(value)
                .ok_or_else(|| invalid(id, property, value))?
            {
                gradient::Background::Color(fill) => (fill, serde_json::json!({ "kind": "none" })),
                gradient::Background::Gradient { payload, fallback } => (fallback, payload),
            };
            set_component_field(
                world,
                entity,
                "sindri.ui.shape",
                "fill",
                serde_json::json!(fill),
            );
            set_component_field(world, entity, "sindri.ui.shape", "gradient", gradient);
        }
        "tint" => {
            let resolved = color(value).ok_or_else(|| invalid(id, property, value))?;
            set_component_field(
                world,
                entity,
                "sindri.ui.image",
                "tint",
                serde_json::json!(resolved),
            );
        }
        "box-shadow" => shadow::apply(world, entity, id, value, viewport)?,
        "border-radius" => {
            let (fraction, absolute) = ("corner_radius", "border_radius");
            // An absolute length stays absolute, as in CSS: the shape keeps
            // it in overlay units, so the layout that sizes the box later
            // does not scale the border or the corners with it.
            if let Some(units) = absolute_length(value, viewport) {
                if units < 0.0 {
                    return Err(invalid(id, property, value));
                }
                set_component_field(world, entity, "sindri.ui.shape", absolute, units.into());
            } else {
                let resolved = size_fraction(world, entity, value, viewport)
                    .ok_or_else(|| invalid(id, property, value))?;
                set_component_field(world, entity, "sindri.ui.shape", fraction, resolved.into());
                set_component_field(world, entity, "sindri.ui.shape", absolute, (-1.0).into());
            }
        }
        // Anything else is not in the property table, which `apply` already
        // filtered by, or is applied before this: sizing and `display`.
        _ => {}
    }
    Ok(())
}

pub(crate) fn set_component_field(
    world: &mut World,
    entity: EntityId,
    type_name: &str,
    field: &str,
    value: serde_json::Value,
) {
    let Some(data) = world.get_mut(entity) else {
        return;
    };
    let Some(payload) = data.components.get_mut(type_name) else {
        return;
    };
    let Some(object) = payload.as_object_mut() else {
        return;
    };
    object.insert(field.to_owned(), value);
}

/// A length in `px`, `vw` or `vh`, in overlay units; `None` for a
/// percentage or a plain number, which are fractions of the element's size.
fn absolute_length(value: &str, viewport: Viewport) -> Option<f32> {
    let value = value.trim();
    if value.ends_with('%') || value.parse::<f32>().is_ok() {
        return None;
    }
    length(value, viewport)
}

fn size_fraction(world: &World, entity: EntityId, value: &str, viewport: Viewport) -> Option<f32> {
    let value = value.trim();
    if let Some(percent) = value.strip_suffix('%') {
        return Some(percent.trim().parse::<f32>().ok()? / 100.0);
    }
    if !value.ends_with("px") && !value.ends_with("vw") && !value.ends_with("vh") {
        return value.parse::<f32>().ok();
    }
    let absolute = length(value, viewport)?;
    let scale = world
        .get(entity)
        .and_then(|data| data.transform_3d)
        .unwrap_or_default()
        .scale_2d();
    let shorter = scale[0].abs().min(scale[1].abs());
    (shorter > f32::EPSILON).then_some((absolute / shorter).max(0.0))
}

pub(crate) fn length(value: &str, viewport: Viewport) -> Option<f32> {
    Length::parse(value)?.resolve(viewport, None)
}

fn anchor(value: &str) -> Option<&'static str> {
    match value.trim() {
        "center" => Some("center"),
        "top" => Some("top"),
        "bottom" => Some("bottom"),
        "left" => Some("left"),
        "right" => Some("right"),
        "top-left" | "top_left" => Some("top_left"),
        "top-right" | "top_right" => Some("top_right"),
        "bottom-left" | "bottom_left" => Some("bottom_left"),
        "bottom-right" | "bottom_right" => Some("bottom_right"),
        _ => None,
    }
}

pub(crate) fn invalid(entity: &str, property: &str, value: &str) -> ApplyError {
    ApplyError::InvalidValue {
        entity: entity.to_owned(),
        property: property.to_owned(),
        value: value.to_owned(),
    }
}

#[cfg(test)]
mod tests;
