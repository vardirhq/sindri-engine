//! One section per component type, and the dispatch that picks it.
//!
//! A component gets a typed editor here rather than a raw JSON field
//! wherever a text box could turn a scene into one that will not load.
//! Adding a component type means a file beside these and one arm in
//! `components_sections`.

pub(super) mod animation;
mod clip_events;
pub(super) mod collider;
pub(super) mod collider3d;
pub(super) mod grid;
pub(crate) mod heading;
pub(super) mod model_animation;
pub(super) mod script;
pub(super) mod script_value;
pub(super) mod styles;
pub(super) mod text;
pub(super) mod tile_volume;
pub(super) mod tilemap;
pub(super) mod weave;

use std::collections::BTreeMap;

use eframe::egui;
use serde_json::Value;
use sindri_core::{ComponentSchemaRegistry, split_part};

use self::animation::animation_section;
use self::grid::{grid_navigation_section, grid_occupant_section};
use self::heading::{SectionAsk, act_on_heading, heading_menu};
use self::script::{script_choice_row, script_exports_section};
use self::text::text_section;
use self::tile_volume::tile_volume_section;
use self::tilemap::tilemap_section;
use self::weave::weave_style_section;
use crate::inspector;
use crate::ui::icons;
use crate::ui::widgets::{
    button::{self, Intent},
    section,
};

use super::super::hierarchy::row::component_label;
use super::super::{GRID_NAVIGATION_COMPONENT, GRID_OCCUPANT_COMPONENT, UI_TEXT_COMPONENT};
use super::field::object_rows;
use super::held::{ApplyFrame, apply_actions};
use super::{InspectorProject, InspectorTools};

/// Draws every component on an entity, editable, and reports what changed.
///
/// The payload is edited in place on a draft; the caller diffs it and turns
/// each difference into a `SetComponent`. Nothing here writes to the world.
pub(super) fn components_sections(
    ui: &mut egui::Ui,
    components: &mut BTreeMap<String, Value>,
    registry: &ComponentSchemaRegistry,
    project: &InspectorProject<'_>,
    tools: &mut InspectorTools<'_>,
    apply: &mut ApplyFrame,
) -> Option<SectionAsk> {
    let InspectorProject {
        scripts,
        assets_root,
        assets,
        animation_texture,
        model_clips,
        collider_room,
        grids,
    } = *project;

    // Weave metadata is deliberately not an engine component, so it gets its
    // authoring surface here rather than a fake registry entry. The stable ID
    // field above this list already authors `#id`; this owns reusable classes.
    weave_style_section(ui, components);

    let grid_size = components
        .get(crate::tilemap::TYPE_NAME)
        .and_then(|payload| crate::tilemap::component(payload).ok())
        .map(|map| (map.columns, map.rows));
    // Whether this entity's cells are boxes, which decides how much of a
    // building panel there is to show: on a solid grid the pointer answers
    // every question the controls used to ask.
    let solid_blocks = components
        .get(crate::tile_volume::GRID_TYPE_NAME)
        .and_then(|payload| {
            serde_json::from_value::<sindri_scene::TileGridComponent>(payload.clone()).ok()
        })
        .is_some_and(|grid| grid.solid_cell().is_some());
    let mut names = components.keys().cloned().collect::<Vec<_>>();
    names.sort_by(|left, right| {
        component_priority(left)
            .cmp(&component_priority(right))
            .then_with(|| left.cmp(right))
    });
    let mut removed = None;
    let has_sprite = collider::has_sprite(components);
    let mut fit = None;
    for name in names {
        // Drawn above as presentation metadata rather than as an opaque
        // component with an uneditable array readout.
        if name == weave::TYPE_NAME {
            continue;
        }
        let payload = components
            .get_mut(&name)
            .expect("the component name came from this map");
        let (open, ask) = component_heading(ui, &name, payload, registry, apply);
        if ask.is_some() {
            removed = ask;
        }
        if !open {
            continue;
        }
        ui.add_space(4.0);

        // A script's @export fields come first and are drawn from what the
        // script declared, which is the whole reason the language is typed.
        // The rest of the payload -- the source, the container -- follows as
        // ordinary rows.
        let is_script = split_part(&name).0 == "sindri.script";
        if is_script {
            script_choice_row(ui, payload, scripts);
            script_exports_section(ui, payload, scripts, assets);
        }
        if name == UI_TEXT_COMPONENT {
            text_section(ui, payload, assets.fonts);
        }
        if name == crate::animation::TYPE_NAME {
            animation_section(ui, payload, assets_root, animation_texture, tools.animation);
        }
        if name == model_animation::TYPE_NAME {
            model_animation::model_animation_section(ui, payload, model_clips);
        }
        if name == crate::tilemap::TYPE_NAME {
            tilemap_section(ui, payload, assets_root, tools.tilemap);
        }
        if name == crate::tile_volume::TYPE_NAME {
            tile_volume_section(
                ui,
                payload,
                assets_root,
                tools.tile_volume,
                tools.occlusion,
                solid_blocks,
            );
        }
        if name == collider::TYPE_NAME {
            fit = fit.or(collider::fit_buttons(ui, has_sprite));
        }
        if name == collider3d::TYPE_NAME {
            collider3d::fit_button(ui, payload, collider_room);
        }
        if name == GRID_NAVIGATION_COMPONENT {
            grid_navigation_section(ui, payload, grid_size);
        }
        if name == GRID_OCCUPANT_COMPONENT {
            grid_occupant_section(ui, payload, grids);
        }
        // The registry's field template is what says which fields this
        // component has, so an instance that wrote none of them still shows all
        // of them.
        // Different components can name the same field (for example, both
        // model components have `asset`); their widgets must be independent.
        ui.push_id(&name, |ui| {
            object_rows(ui, &name, payload, registry, assets, is_script);
        });
        ui.add_space(5.0);
    }
    // After the loop, because a fit writes the occluder as well as the
    // collider, and the loop holds one component at a time.
    if let Some(to) = fit {
        collider::apply_fit(ui, components, assets_root, to);
    }
    removed
}

/// A component's heading: its name, its remove button and pending edits, and
/// the menu a right-click on it opens. Answers whether it is open, and what
/// it asked of the entity: removing it, or naming the part.
fn component_heading(
    ui: &mut egui::Ui,
    name: &str,
    payload: &mut Value,
    registry: &ComponentSchemaRegistry,
    apply: &mut ApplyFrame,
) -> (bool, Option<SectionAsk>) {
    let title = component_label(name);
    let removable = inspector::is_removable(name);
    let mut removed = None;
    let mut heading = None;
    // The same icons the hierarchy gives these entities, so a row and its
    // component are recognisably the same thing.
    let open = section::component_with_menu(
        ui,
        egui::Id::unique(("inspector-component", name)),
        icons::for_component(name),
        &title,
        |ui| {
            if removable
                && button::row_icon(
                    ui,
                    icons::REMOVE,
                    Intent::Danger,
                    &format!("Remove {title}"),
                )
                .clicked()
            {
                removed = Some(SectionAsk::Remove(name.to_owned()));
            }
            // In the header, whether or not the fields show, so edits that
            // have not reached the scene are not forgotten behind a fold,
            // and so appearing moves no field out from under the caret.
            apply_actions(ui, name, apply);
        },
        |ui| heading_menu(ui, name, &title, removable, registry, &mut heading),
    );
    if let Some(asked) = heading
        && let Some(ask) = act_on_heading(ui, name, payload, asked)
    {
        removed = Some(ask);
    }
    (open, removed)
}

/// Authoring tools precede the geometry they operate on.
///
/// Alphabetical component order put Tile Grid before Tile Volume, pushing the
/// Build controls below the inspector fold. All other components keep their
/// stable lexical order.
fn component_priority(name: &str) -> u8 {
    u8::from(name != crate::tile_volume::TYPE_NAME)
}
