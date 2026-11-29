//! What the person is pointing at, on the screen rather than in the world.
//!
//! Runtime state beside the world, derived from what a scene authors and never
//! serialized. A host updates it once a frame before scripts run.

mod box_model;
mod choice;
mod clip;
mod controls;
mod editing;
mod flex;
mod grid;
mod hierarchy;
mod holds;
mod layout;
mod layout_pass;
mod measure;
mod memo;
mod navigation;
mod rect;
mod slider;
mod widgets;

use std::collections::{BTreeMap, BTreeSet};

use crate::{UiAnchor, UiImageComponent, UiShapeComponent, UiTextComponent};
use serde::Deserialize;
use sindri_core::{
    ComponentRegistryError, ComponentSchemaRegistry, EntityId, PressId, PressPhase, Presses,
    SceneComponent, VirtualStick, World,
};

pub use box_model::{UiAlignSelf, UiBoxComponent, UiSides};
pub use choice::{UiDropdownComponent, UiOptionComponent, dropdown_options};
pub use editing::UiCaret;
pub use grid::{UiGridComponent, UiTrack};
pub use hierarchy::{UiHierarchy, UiPlaced};
pub use layout::{UiAlign, UiDirection, UiJustify, UiLayoutBox, UiLayoutChild, UiLayoutComponent};
pub use measure::{UiTextSizes, measure_ui_text, measure_ui_text_on};
pub use rect::{SafeArea, ScreenExtent, ScreenRect};
pub use slider::{UiSliderComponent, UiSliderOrientation};
pub use widgets::{UiInput, UiScrollComponent, UiTextInputComponent, UiToggleComponent};

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct UiButtonComponent {
    #[serde(default)]
    pub label: String,
    /// Shown but not pressable: no hover, no press, no focus, and Weave's
    /// `:disabled` to say so.
    #[serde(default)]
    pub disabled: bool,
    /// Takes focus when it appears and nothing else has it, so a menu is
    /// ready for a pad or the arrows; as HTML's `autofocus`.
    #[serde(default)]
    pub autofocus: bool,
}

impl SceneComponent for UiButtonComponent {
    const TYPE_NAME: &'static str = "sindri.ui.button";
}

#[derive(Clone, Debug, Default)]
pub struct ScreenUi {
    viewport_half: [f32; 2],
    rects: BTreeMap<EntityId, Element>,
    hovered: Option<EntityId>,
    /// Each press holding a button: what it landed on, and whether it is over
    /// it now.
    holds: BTreeMap<PressId, holds::Hold>,
    /// The stick a thumb makes anywhere on screen it lands off the buttons.
    thumb_stick: VirtualStick,
    /// What the last presses were read against, to place a stick's anchor.
    extent: Option<ScreenExtent>,
    clicked: Option<EntityId>,
    pointer_overlay: Option<[f32; 2]>,
    slider_drag: Option<(EntityId, PressId)>,
    slider_changed: Option<EntityId>,
    focused: Option<EntityId>,
    changed: BTreeSet<EntityId>,
    submitted: Option<EntityId>,
    pointer_began: bool,
    scroll_drag: Option<(EntityId, PressId, f32, f32, bool)>,
    /// Whether this step's pointer pass has run, so `read_controls` after it
    /// keeps what the pointer changed instead of starting the step again.
    presses_read: bool,
    /// The way a pad's stick was pushed last step, so a push moves focus once.
    stick: Option<navigation::Toward>,
    /// Each text field's caret and selection, once someone has edited it.
    carets: BTreeMap<EntityId, editing::UiCaret>,
    /// What a copy or cut put on the clipboard this step.
    copied: Option<String>,
    /// The `autofocus` controls that were on screen last step, so one that
    /// arrives is noticed.
    autofocused: BTreeSet<EntityId>,
    /// What `rects` was laid out from, so an unchanged screen keeps it.
    laid_from: Option<memo::LayoutInputs>,
}

#[derive(Clone, Copy, Debug)]
struct Element {
    rect: ScreenRect,
    layer: i32,
    pressable: bool,
    clip: Option<ScreenRect>,
    /// A scroll region's measured content height.
    content: Option<f32>,
}

impl ScreenUi {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn update(
        &mut self,
        world: &mut World,
        components: &ComponentSchemaRegistry,
        extent: ScreenExtent,
        presses: &Presses,
    ) -> Result<(), ComponentRegistryError> {
        self.viewport_half = extent.half();
        self.rects = Self::place(world, components, extent, &UiTextSizes::new())?;
        self.laid_from = None;
        self.read_presses(world, extent, presses);
        Ok(())
    }

    /// Hit-tests `presented`, what is actually on screen, while writing
    /// what the pointer does (a slider dragged) into `world`.
    ///
    /// For a host whose screen UI is styled: a stylesheet can move and resize
    /// elements, and a click belongs to where an element is drawn, not where
    /// the scene first put it. `presented` must be a styled copy of `world`,
    /// with the same entities.
    pub fn update_presented(
        &mut self,
        presented: &World,
        world: &mut World,
        components: &ComponentSchemaRegistry,
        extent: ScreenExtent,
        presses: &Presses,
    ) -> Result<(), ComponentRegistryError> {
        self.viewport_half = extent.half();
        self.rects = Self::place(presented, components, extent, &UiTextSizes::new())?;
        self.laid_from = None;
        self.read_presses(world, extent, presses);
        Ok(())
    }

    /// Lays the screen out from `drawn`, the world as it was drawn, for
    /// [`Self::read`] to hit-test against until the next draw.
    ///
    /// For a host that styles its world only while drawing it: the steps in
    /// between hit-test the geometry that was on screen, without styling the
    /// world again for every one of them.
    pub fn lay_out(
        &mut self,
        drawn: &World,
        components: &ComponentSchemaRegistry,
        extent: ScreenExtent,
        text: &UiTextSizes,
    ) -> Result<(), ComponentRegistryError> {
        self.viewport_half = extent.half();
        let inputs = memo::LayoutInputs::of(drawn, extent, text);
        if self.laid_from.as_ref() == Some(&inputs) {
            return Ok(());
        }
        self.rects = Self::place(drawn, components, extent, text)?;
        self.laid_from = Some(inputs);
        Ok(())
    }

    /// Reads the presses against the layout [`Self::lay_out`] last made,
    /// writing what they did to `world`.
    pub fn read(&mut self, world: &mut World, extent: ScreenExtent, presses: &Presses) {
        self.viewport_half = extent.half();
        self.read_presses(world, extent, presses);
    }

    /// The element held down under the pointer, or being dragged: what a
    /// stylesheet's `:active` means.
    #[must_use]
    pub fn active(&self) -> Option<EntityId> {
        self.slider_drag
            .map(|(dragged, _)| dragged)
            .or_else(|| self.held_element())
    }

    /// The stick a thumb makes, from presses that landed off every button.
    ///
    /// The one to read where there is a screen: the input's own stick takes
    /// whatever finger lands first, the jump thumb included.
    #[must_use]
    pub const fn stick(&self) -> &VirtualStick {
        &self.thumb_stick
    }

    /// Where the screen's stick was anchored, in overlay units, like every
    /// other position a script places UI with.
    #[must_use]
    pub fn stick_anchor(&self, presses: &Presses) -> Option<[f32; 2]> {
        let anchor = self.thumb_stick.anchor(presses)?;
        self.extent?.pointer(anchor)
    }

    #[must_use]
    pub const fn pointer_overlay(&self) -> Option<[f32; 2]> {
        self.pointer_overlay
    }

    #[must_use]
    pub fn viewport_aspect(&self) -> f32 {
        let aspect = self.viewport_half[0];
        if aspect > 0.0 { aspect } else { 1.0 }
    }

    #[must_use]
    pub const fn hovered(&self) -> Option<EntityId> {
        self.hovered
    }

    #[must_use]
    pub const fn captures_pointer(&self) -> bool {
        // A list being dragged keeps the pointer even once the finger has left
        // it, as a slider does: the drag is the list's until it is let go.
        self.hovered.is_some()
            || self.slider_drag.is_some()
            || matches!(self.scroll_drag, Some((_, _, _, _, true)))
    }

    #[must_use]
    pub fn is_hovered(&self, entity: EntityId) -> bool {
        self.hovered == Some(entity)
    }

    #[must_use]
    pub fn is_pressed(&self, entity: EntityId) -> bool {
        self.clicked == Some(entity)
    }

    #[must_use]
    pub fn is_held(&self, entity: EntityId) -> bool {
        self.slider_drag
            .is_some_and(|(dragged, _)| dragged == entity)
            || self.is_held_by_press(entity)
    }

    #[must_use]
    pub fn slider_changed(&self, entity: EntityId) -> bool {
        self.slider_changed == Some(entity)
    }

    #[must_use]
    pub fn rect(&self, entity: EntityId) -> Option<ScreenRect> {
        self.rects.get(&entity).map(|element| element.rect)
    }

    /// How tall a scroll region's content was when last laid out.
    #[must_use]
    pub fn scroll_content(&self, entity: EntityId) -> Option<f32> {
        self.rects.get(&entity).and_then(|element| element.content)
    }

    fn place(
        world: &World,
        components: &ComponentSchemaRegistry,
        extent: ScreenExtent,
        text: &UiTextSizes,
    ) -> Result<BTreeMap<EntityId, Element>, ComponentRegistryError> {
        let mut placements = BTreeMap::new();
        let hierarchy = UiHierarchy::measured(world, components, text)?;
        // Text that draws nothing else is drawn in its `bounds`, pivoted on
        // its anchor rather than centred: the box a click should find.
        let words: BTreeMap<EntityId, UiTextComponent> = components
            .query::<UiTextComponent>(world)?
            .into_iter()
            .filter(|(entity, _)| {
                world.get(*entity).is_some_and(|data| {
                    !data.components.contains_key(UiShapeComponent::TYPE_NAME)
                        && !data.components.contains_key(UiImageComponent::TYPE_NAME)
                })
            })
            .collect();
        for (entity, anchor, layer, pressable) in Self::elements(world, components)? {
            if !world.is_active(entity) {
                continue;
            }
            let Some(data) = world.get(entity) else {
                continue;
            };
            let placed = hierarchy.placement_or(entity, anchor);
            let origin = extent.anchor_origin(placed.anchor.unit_offset());
            let size = placed.size_or(data.transform_3d.unwrap_or_default().scale_2d());
            let clip = hierarchy.clip_rect(world, entity, extent);
            let mut rect = ScreenRect {
                center: [origin[0] + placed.offset.x, origin[1] + placed.offset.y],
                size,
            };
            if let Some(text) = words.get(&entity)
                && text.bounds.iter().all(|side| *side > 0.0)
            {
                let unit = text.anchor.unit_offset();
                rect = ScreenRect {
                    center: [
                        rect.center[0] - unit[0] * text.bounds[0] / 2.0,
                        rect.center[1] - unit[1] * text.bounds[1] / 2.0,
                    ],
                    size: text.bounds,
                };
            }
            placements.insert(
                entity,
                Element {
                    rect,
                    clip,
                    layer,
                    pressable,
                    content: hierarchy.scroll_content(entity),
                },
            );
        }
        Ok(placements)
    }

    fn elements(
        world: &World,
        components: &ComponentSchemaRegistry,
    ) -> Result<Vec<(EntityId, UiAnchor, i32, bool)>, ComponentRegistryError> {
        let mut found: BTreeMap<EntityId, (UiAnchor, i32, bool)> = BTreeMap::new();
        for (entity, image) in components.query::<UiImageComponent>(world)? {
            found.insert(entity, (image.anchor, image.layer, false));
        }
        for (entity, shape) in components.query::<UiShapeComponent>(world)? {
            found
                .entry(entity)
                .or_insert((shape.anchor, shape.layer, false));
        }
        for (entity, text) in components.query::<UiTextComponent>(world)? {
            found
                .entry(entity)
                .or_insert((text.anchor, text.layer, false));
        }
        for (entity, button) in components.query::<UiButtonComponent>(world)? {
            if !button.disabled {
                found
                    .entry(entity)
                    .or_insert((UiAnchor::Center, 0, false))
                    .2 = true;
            }
        }
        for (entity, slider) in components.query::<UiSliderComponent>(world)? {
            if !slider.disabled {
                found
                    .entry(entity)
                    .or_insert((UiAnchor::Center, 0, false))
                    .2 = true;
            }
        }
        for name in [
            UiToggleComponent::TYPE_NAME,
            UiTextInputComponent::TYPE_NAME,
            UiScrollComponent::TYPE_NAME,
            UiDropdownComponent::TYPE_NAME,
            UiOptionComponent::TYPE_NAME,
        ] {
            for (entity, data) in world.entities() {
                if let Some(payload) = data.components.get(name)
                    && payload.get("disabled").and_then(serde_json::Value::as_bool) != Some(true)
                {
                    found
                        .entry(entity)
                        .or_insert((UiAnchor::Center, 0, false))
                        .2 = true;
                }
            }
        }
        Ok(found
            .into_iter()
            .map(|(entity, (anchor, layer, pressable))| (entity, anchor, layer, pressable))
            .collect())
    }

    fn read_presses(&mut self, world: &mut World, extent: ScreenExtent, presses: &Presses) {
        self.extent = Some(extent);
        self.read_screen_presses(world, extent, presses);
        // After the buttons, so a thumb a button just took is not the stick's.
        let mut stick = std::mem::take(&mut self.thumb_stick);
        stick.update_where(presses, |press| !self.holds_press(press.id()));
        self.thumb_stick = stick;
    }

    fn read_screen_presses(&mut self, world: &mut World, extent: ScreenExtent, presses: &Presses) {
        // The pointer pass is the first thing in a step, so the step's
        // changes start here: a drag's change must survive to the scripts.
        self.changed.clear();
        self.presses_read = true;
        self.pointer_began = presses.began().next().is_some();
        self.clicked = None;
        self.slider_changed = None;
        self.pointer_overlay = presses
            .focus()
            .and_then(|position| extent.pointer(position));
        self.hovered = self
            .pointer_overlay
            .and_then(|point| self.topmost_at(point));

        let scrolling = self.read_scroll_drag(world, extent, presses);
        self.read_holds(world, extent, presses);
        if scrolling {
            return;
        }

        // A slider owns the exact press that began its drag. Follow that press
        // by identity rather than whichever press is currently primary, so a
        // second finger cannot steal or prematurely end an interaction.
        if let Some((entity, id)) = self.slider_drag {
            let Some(press) = presses.get(id) else {
                self.slider_drag = None;
                return;
            };
            if press.phase() == PressPhase::Cancelled {
                self.slider_drag = None;
                return;
            }
            if let Some(point) = extent.pointer(press.position()) {
                self.update_slider(world, entity, point);
            }
            if press.phase() == PressPhase::Ended {
                self.slider_drag = None;
            }
            return;
        }

        // A touch has no hover, and hosts may report more than one pointer
        // device for the same physical gesture. Start from the press that
        // actually began over a slider instead of asking `primary()` and then
        // borrowing the global focus position. The latter silently ignores a
        // valid touch whenever another press happens to sort first.
        for press in presses.began() {
            if press.phase() == PressPhase::Cancelled {
                continue;
            }
            let Some(point) = extent.pointer(press.position()) else {
                continue;
            };
            let Some(entity) = self.topmost_at(point) else {
                continue;
            };
            if !Self::is_slider(world, entity) {
                continue;
            }
            self.slider_drag = Some((entity, press.id()));
            self.update_slider(world, entity, point);
            if press.phase() != PressPhase::Live {
                self.slider_drag = None;
            }
            return;
        }
    }

    fn update_slider(&mut self, world: &mut World, entity: EntityId, point: [f32; 2]) {
        let Some(element) = self.rects.get(&entity) else {
            return;
        };
        let Some(data) = world.get_mut(entity) else {
            return;
        };
        let Some(payload) = data.components.get_mut(UiSliderComponent::TYPE_NAME) else {
            return;
        };
        let Ok(slider) = serde_json::from_value::<UiSliderComponent>(payload.clone()) else {
            return;
        };
        if slider.disabled {
            return;
        }
        if element.rect.size[0] <= 0.0 || element.rect.size[1] <= 0.0 {
            return;
        }
        let normalized = match slider.orientation {
            UiSliderOrientation::Horizontal => {
                let low = element.rect.center[0] - element.rect.size[0] / 2.0;
                ((point[0] - low) / element.rect.size[0]).clamp(0.0, 1.0)
            }
            UiSliderOrientation::Vertical => {
                // Overlay Y grows upward, so bottom is minimum and top is
                // maximum without reversing the normalized coordinate.
                let low = element.rect.center[1] - element.rect.size[1] / 2.0;
                ((point[1] - low) / element.rect.size[1]).clamp(0.0, 1.0)
            }
        };
        let value = slider.value_at(normalized);
        if (value - slider.value).abs() <= f32::EPSILON {
            return;
        }
        payload["value"] = serde_json::json!(value);
        self.slider_changed = Some(entity);
    }

    /// The frontmost element at `point`, in overlay units, pressable or not,
    /// as last laid out: what a devtools picker selects when the game is
    /// clicked.
    #[must_use]
    pub fn element_at(&self, point: [f32; 2]) -> Option<EntityId> {
        self.rects
            .iter()
            .filter(|(_, element)| {
                element.rect.contains(point)
                    && element.clip.is_none_or(|clip| {
                        clip.size[0] > 0.0 && clip.size[1] > 0.0 && clip.contains(point)
                    })
            })
            .max_by_key(|(entity, element)| (element.layer, entity.index()))
            .map(|(entity, _)| *entity)
    }

    /// The frontmost element at `point`, in overlay units, that a press would
    /// reach: a button, a toggle, a field. What a host asks before it decides
    /// a finger is for the screen's UI rather than its own controls.
    #[must_use]
    pub fn pressable_at(&self, point: [f32; 2]) -> Option<EntityId> {
        self.topmost_at(point)
    }

    fn topmost_at(&self, point: [f32; 2]) -> Option<EntityId> {
        self.rects
            .iter()
            .filter(|(_, element)| {
                element.pressable
                    && element.rect.contains(point)
                    && element.clip.is_none_or(|clip| {
                        clip.size[0] > 0.0 && clip.size[1] > 0.0 && clip.contains(point)
                    })
            })
            .max_by_key(|(entity, element)| (element.layer, entity.index()))
            .map(|(entity, _)| *entity)
    }
}
