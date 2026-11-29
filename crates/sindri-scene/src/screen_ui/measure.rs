//! What text elements measure, for the layouts that size to them.
//!
//! A label's size is decided by its font, and only a host holding that font
//! can work it out: the layout in this crate has no glyphs. So a host measures
//! the text elements that asked to fit their words, through the same shaping
//! it draws them with, and hands the sizes to layout, drawing and hit-testing
//! alike. An element that did not ask keeps its authored size, and a host that
//! measures nothing lays everything out as it did before.

use std::collections::BTreeMap;

use sindri_core::{ComponentRegistryError, ComponentSchemaRegistry, EntityId, World};
use sindri_render::TextRenderer;

use super::UiBoxComponent;
use super::layout_pass::lay_out;
use crate::{UiTextComponent, UiTextWrap};

/// Each measured text element's words, across and down, in overlay units.
pub type UiTextSizes = BTreeMap<EntityId, [f32; 2]>;

/// Measures every text element whose box asks to fit its content.
///
/// On an axis it fits, a text is measured with no limit there, so a label is
/// one line as wide as its words; on an axis it does not, its own bounds hold,
/// so a paragraph of fixed width fits its height to the lines it wraps into.
/// A text whose font is not bound measures nothing and keeps its own size.
pub fn measure_ui_text(
    world: &World,
    components: &ComponentSchemaRegistry,
    text: &mut TextRenderer,
) -> Result<UiTextSizes, ComponentRegistryError> {
    measure_ui_text_on(world, components, text, None)
}

/// [`measure_ui_text`] for a screen `pixels_high` pixels tall, which lines
/// text as a browser does: whole-pixel line heights from whole-pixel font
/// metrics, the same as the frame then draws it with.
pub fn measure_ui_text_on(
    world: &World,
    components: &ComponentSchemaRegistry,
    text: &mut TextRenderer,
    pixels_high: Option<f32>,
) -> Result<UiTextSizes, ComponentRegistryError> {
    // The overlay is two units tall, its top at one.
    let rows = |instance: sindri_render::TextInstance| match pixels_high {
        Some(high) if high > 0.0 => instance.with_pixel_rows(2.0 / high, 1.0),
        _ => instance,
    };
    let boxes: BTreeMap<EntityId, UiBoxComponent> = components
        .query::<UiBoxComponent>(world)?
        .into_iter()
        .filter(|(_, own)| own.fit_content.iter().any(|fits| *fits))
        .collect();
    let mut sizes = UiTextSizes::new();
    if boxes.is_empty() {
        return Ok(sizes);
    }
    for (entity, component) in components.query::<UiTextComponent>(world)? {
        let Some(own) = boxes.get(&entity) else {
            continue;
        };
        if !world.is_active(entity) {
            continue;
        }
        let mut component = component;
        for (axis, fits) in own.fit_content.iter().enumerate() {
            if *fits {
                component.bounds[axis] = 0.0;
            }
        }
        let Ok(instance) = component.instance([0.0, 0.0]) else {
            continue;
        };
        if let Some(size) = text.measure(&rows(instance)) {
            sizes.insert(entity, size);
        }
    }
    rewrap(world, components, text, &boxes, &mut sizes, &rows)?;
    Ok(sizes)
}

/// Measures wrapping text again at the width its layout gave it.
///
/// A paragraph's height depends on its width, and a width a layout decides
/// (stretched across a column, shrunk to fit a row, a share of a parent that
/// grew) is known only once laid out. So the text measured as one line is
/// laid out, and each wrapping text narrower than that line is measured again
/// inside the width it got, which is the size it then lays out at: CSS's
/// lines wrapping to their box, and the box as tall as its lines.
fn rewrap(
    world: &World,
    components: &ComponentSchemaRegistry,
    text: &mut TextRenderer,
    boxes: &BTreeMap<EntityId, UiBoxComponent>,
    sizes: &mut UiTextSizes,
    rows: &dyn Fn(sindri_render::TextInstance) -> sindri_render::TextInstance,
) -> Result<(), ComponentRegistryError> {
    let wrapping: Vec<(EntityId, UiTextComponent)> = components
        .query::<UiTextComponent>(world)?
        .into_iter()
        .filter(|(entity, component)| {
            component.wrap != UiTextWrap::None
                && sizes.contains_key(entity)
                && boxes.get(entity).is_some_and(|own| own.fit_content[1])
        })
        .collect();
    if wrapping.is_empty() {
        return Ok(());
    }
    let laid = lay_out(world, components, sizes)?;
    for (entity, mut component) in wrapping {
        let (Some(own), Some(words), Some(given)) = (
            boxes.get(&entity),
            sizes.get(&entity).copied(),
            laid.sizes.get(&entity),
        ) else {
            continue;
        };
        let inset = own.inset();
        let width = (given[0].abs() - inset[1] - inset[3]).max(0.0);
        // Within a thousandth of its one line is its one line: rounding, not
        // a narrower box.
        if width <= f32::EPSILON || width >= words[0] - 1e-3 {
            continue;
        }
        component.bounds = [width, 0.0];
        let Ok(instance) = component.instance([0.0, 0.0]) else {
            continue;
        };
        if let Some(size) = text.measure(&rows(instance)) {
            sizes.insert(entity, [width, size[1]]);
        }
    }
    Ok(())
}
