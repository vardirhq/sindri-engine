//! Which components ship with the engine, and what each one consists of.
//!
//! Two things are recorded per type and they are not the same thing.
//!
//! The **field template** is what the component *has*: every field, at the
//! value it takes when nobody has said. An editor draws a component by filling
//! this out with whatever the instance stored, so the same component shows the
//! same rows however it was authored. The registry checks each template against
//! what serde will actually ask the type for, so one that drifts from its
//! struct is a startup error rather than a row quietly missing from a panel.
//!
//! The **default payload** is what a *fresh* one is. Only some types have one:
//! a component that names a font, a sheet, another entity, or a clip has no
//! blank the engine can invent, and a button that adds a component the engine
//! then rejects is worse than no button. Those types are registered with fields
//! and no default, and whoever owns a project — the editor — completes them.
//!
//! Conflating the two is what made `sindri.ui.text` inspect as two rows when it
//! has seven.

use sindri_core::{BUILTIN_BLOCKS, ComponentSchemaRegistry, TagsComponent};

use crate::animation::SpriteAnimationComponent;
use crate::audio::AudioSourceComponent;
use crate::components::{
    EnvironmentComponent, GridNavigationComponent, GridOccupantComponent, GridPlacementComponent,
    LightComponent, MeshComponent, NaturalTerrainDocument, RoomReflectionComponent, SkyComponent,
    TileGridComponent, TileVolumeComponent, TilemapComponent, UiImageComponent, UiTextComponent,
    VoxelGeneratorDocument, VoxelWorldComponent,
};
use crate::effects::EffectBurstComponent;
use crate::screen_ui::{
    UiBoxComponent, UiButtonComponent, UiGridComponent, UiLayoutComponent, UiSliderComponent,
};
use crate::textures::PROCEDURAL_TEXTURES;

use super::SceneExtractError;

/// The registry every `SceneExtractor` starts from.
pub(super) fn builtin_components() -> Result<ComponentSchemaRegistry, SceneExtractError> {
    let mut components = ComponentSchemaRegistry::default();
    register_drawables(&mut components)?;
    register_gameplay(&mut components)?;
    // What the fields are for, once every field exists to be described.
    super::meanings::describe_builtins(&mut components)?;
    Ok(components)
}

/// A light is aimed by its entity's rotation, so a fresh one is only its
/// color and strength: a warm sun at full intensity.
fn register_light(components: &mut ComponentSchemaRegistry) -> Result<(), SceneExtractError> {
    components.register_with_default::<LightComponent>(
        "Light",
        serde_json::to_value(LightComponent::default()).expect("a light serializes"),
    )?;
    Ok(())
}

/// Both start from the checker, which shows at once which way round they are.
fn register_surroundings(
    components: &mut ComponentSchemaRegistry,
) -> Result<(), SceneExtractError> {
    components.register_with_default::<SkyComponent>(
        "Sky",
        serde_json::to_value(SkyComponent::default()).expect("a sky serializes"),
    )?;
    components.register_with_default::<RoomReflectionComponent>(
        "Room Reflection",
        serde_json::to_value(RoomReflectionComponent::default()).expect("a room serializes"),
    )?;
    Ok(())
}

/// Scene-wide presentation defaults exposed by the component catalogue.
fn register_environment(components: &mut ComponentSchemaRegistry) -> Result<(), SceneExtractError> {
    components.register_with_default::<EnvironmentComponent>(
        "Environment",
        serde_json::json!({
            "background": [0.035, 0.045, 0.065, 1.0],
            "ambient_color": [1.0, 1.0, 1.0],
            "ambient_intensity": 1.0,
            "shadows": {
                "enabled": true,
                "distance": 48.0,
                "map_size": 1024,
                "bias": 0.002,
                "softness": 0.0
            },
            "ambient_occlusion": {
                "enabled": true,
                "strength": 0.65,
                "screen_space": false,
                "radius": 0.5
            },
            "fog": {
                "enabled": false,
                "color": [0.55, 0.65, 0.75],
                "start": 24.0,
                "distance": 64.0,
                "density": 0.0,
                "height": 0.0,
                "height_falloff": 0.0
            },
            "post_process": {
                "exposure": 0.0,
                "contrast": 1.0,
                "saturation": 1.0,
                "tone_mapping": "none",
                "vignette": 0.0,
                "hdr": false,
                "antialias": false
            },
            "bloom": {
                "enabled": false,
                "threshold": 0.65,
                "knee": 0.20,
                "intensity": 0.45,
                "passes": 3
            },
            "depth_of_field": {
                "enabled": false,
                "focus": 0.55,
                "range": 0.12,
                "falloff": 0.3,
                "blur": 0.004
            },
            "night_vision": {
                "enabled": false,
                "threshold": 0.12,
                "blur": 0.006,
                "grey": 0.85
            },
            "lighting_2d": {
                "enabled": false,
                "ambient": [0.25, 0.25, 0.3]
            }
        }),
    )?;
    Ok(())
}

/// Everything a scene puts on the screen.
/// The components that place UI elements: a flex line, a grid, and the box
/// each element brings to them.
fn register_ui_layout(components: &mut ComponentSchemaRegistry) -> Result<(), SceneExtractError> {
    // A centred column preserves the layout behavior scenes had before
    // alignment/distribution became authorable.
    components.register_with_default::<UiLayoutComponent>(
        "UI Layout",
        serde_json::json!({
            "direction": "column",
            "spacing": 0.25,
            "justify": "center",
            "align": "center",
            "wrap": false,
            "fit_content": [false, false]
        }),
    )?;
    // No room either side and CSS's item defaults: adding a box changes
    // nothing until something is set, so it can go on any element.
    components.register_with_default::<UiBoxComponent>(
        "UI Box",
        serde_json::json!({
            "margin": [0.0, 0.0, 0.0, 0.0],
            "padding": [0.0, 0.0, 0.0, 0.0],
            "border": [0.0, 0.0, 0.0, 0.0],
            "grow": 0.0,
            "shrink": 1.0,
            "basis": -1.0,
            "order": 0,
            "align_self": "auto",
            "min_size": [0.0, 0.0],
            "max_size": [0.0, 0.0],
            "percent_size": [0.0, 0.0],
            "fit_content": [false, false],
            "grid_column": [0, 0],
            "grid_row": [0, 0],
            "absolute": false,
            "inset": [null, null, null, null],
            "content_box": false,
            "auto_margin": [false, false, false, false],
            "translate": [[0.0, 0.0], [0.0, 0.0]]
        }),
    )?;
    // Two equal columns: the smallest grid that shows it is one, and adding
    // it to a panel lays its children out in pairs at once.
    components.register_with_default::<UiGridComponent>(
        "UI Grid",
        serde_json::json!({
            "columns": ["1fr", "1fr"],
            "rows": [],
            "gap": [0.05, 0.05],
            "justify_items": "stretch",
            "align_items": "stretch",
            "fit_content": [false, false],
            "auto_columns": [],
            "auto_rows": []
        }),
    )?;
    Ok(())
}

fn register_drawables(components: &mut ComponentSchemaRegistry) -> Result<(), SceneExtractError> {
    // Each default is what a freshly added component of that type looks
    // like, and is what makes the type addable at all. They are chosen to
    // be visible rather than neutral: a sprite added to an entity should
    // appear, or the author is left wondering whether the click worked.
    super::registry_cameras::register_cameras(components)?;
    register_environment(components)?;
    register_light(components)?;
    register_surroundings(components)?;
    // An asset reference has no honest blank model the engine can invent.
    components.register_with_fields::<crate::ModelComponent>(
        "Model",
        serde_json::json!({ "asset": "models/model.glb", "layer": 0, "occluded_color": null }),
    )?;
    components.describe::<crate::ModelComponent>([(
        "asset",
        sindri_core::FieldMeaning::Asset(sindri_core::AssetKind::Model),
    )])?;
    register_material(components)?;
    components.register_with_default::<MeshComponent>(
        "Mesh",
        serde_json::json!({
            "primitive": "cube",
            "texture": PROCEDURAL_TEXTURES[0].reference,
            "layer": 0,
            "surface": null
        }),
    )?;
    components.describe::<MeshComponent>([(
        "primitive",
        sindri_core::FieldMeaning::choice(crate::MeshPrimitive::NAMES),
    )])?;
    two_d::register_sprite(components)?;
    // The UI half of the same picture: anchored to the middle of the
    // viewport, because an element that appears off the edge of the screen
    // looks like a click that did nothing.
    components.register_with_default::<UiImageComponent>(
        "UI Image",
        serde_json::json!({
            "texture": PROCEDURAL_TEXTURES[0].reference,
            "anchor": "center",
            "tint": [1.0, 1.0, 1.0, 1.0],
            "layer": 0,
            // Full, and emptying rightwards: an element added to a scene
            // should appear whole, and a bar that a script never drives is
            // a picture, which is what this component was before.
            "fill": { "amount": 1.0, "from": "left" },
            "draw": "simple", "border_scale": 2.0 / 720.0
        }),
    )?;
    // A button is a hit area: its rect is the entity's transform, so one
    // added to an entity that already draws something is immediately
    // pressable, and one on a bare entity is a hit area with no art.
    components.register_with_default::<UiButtonComponent>(
        "UI Button",
        serde_json::json!({ "label": "", "disabled": false, "autofocus": false }),
    )?;
    components.register_with_default::<UiSliderComponent>(
        "UI Slider",
        serde_json::json!({
            "label": "",
            "orientation": "horizontal",
            "min": 0.0,
            "max": 1.0,
            "step": 0.0,
            "value": 0.0,
            "disabled": false,
            "autofocus": false
        }),
    )?;
    super::widget_registry::register(components)?;
    register_ui_layout(components)?;
    // A visible burst, because one that threw nothing would look like a
    // component that does not work.
    components.register_with_default::<EffectBurstComponent>(
        "Effect Burst",
        serde_json::json!({
            "texture": PROCEDURAL_TEXTURES[0].reference,
            "count": 12,
            "speed": 4.0,
            "spread": 0.5,
            "lifetime": 0.5,
            "size": 0.1,
            "tint": [1.0, 1.0, 1.0, 1.0],
            "fade": true,
            "drag": 0.25,
            "layer": 0
        }),
    )?;
    // Fields but no default: an animation with no sheet and no clips is a
    // component that does nothing, and one with an invented sheet would
    // claim a texture is laid out a way it is not. The editor completes it
    // from the entity's own sheet.
    components.register_with_fields::<SpriteAnimationComponent>(
        "Sprite Animation",
        serde_json::json!({ "clips": {}, "playing": null, "speed": 1.0 }),
    )?;
    components.register_with_default::<crate::ModelAnimationComponent>(
        "Model Animation",
        serde_json::json!({ "playing": null, "speed": 1.0, "fade": 0.2, "once": [] }),
    )?;
    // One short sequence that moves nothing yet: something to add tracks
    // and cues to, rather than an empty map with nowhere to begin.
    components.register_with_default::<crate::SequenceComponent>(
        "Sequence",
        serde_json::json!({
            "sequences": {
                "intro": { "duration": 2.0, "looping": false, "tracks": [], "cues": [] }
            },
            "playing": null,
            "speed": 1.0
        }),
    )?;
    register_ui_text(components)?;
    // A shape is drawn rather than painted, so its "art" is the numbers below
    // and the blank has to be a shape you can see: a mint outlined rectangle,
    // which is the panel border that most of a UI is made of. A default of
    // nothing — no fill, no stroke — would add a component that draws
    // absolutely nothing and read as a broken button.
    two_d::register_shapes(components)?;
    two_d::register_lights(components)?;
    two_d::register_land(components)?;
    two_d::register_particles(components)?;
    two_d::register_sprite_mask(components)?;
    register_tiles(components)?;
    Ok(())
}

/// The retiring flat map and the stackable replacement beside it.
fn register_tiles(components: &mut ComponentSchemaRegistry) -> Result<(), SceneExtractError> {
    // A one-by-one map of one empty cell: the smallest tilemap that is
    // still a valid one, so adding the component in the editor gives
    // something to paint into rather than something to repair.
    components.register_with_default::<TilemapComponent>(
        "Tilemap",
        serde_json::json!({
            "texture": PROCEDURAL_TEXTURES[0].reference,
            "palette": [],
            "columns": 1,
            "rows": 1,
            "tile_size": [1.0, 1.0],
            "tile_overhang": 0.0,
            "projection": "orthogonal",
            "tiles": [null],
            "tint": [1.0, 1.0, 1.0, 1.0],
            "layer": 0,
            "normal_map": ""
        }),
    )?;
    components.register_with_default::<TileGridComponent>(
        "Tile Grid",
        serde_json::json!({
            "columns": 1,
            "rows": 1,
            "cell_size": [1.0, 1.0],
            "level_step": [0.0, 0.5],
            "depth_step": 0.0,
            "projection": "orthogonal",
            // Flattened by default, so every grid written before blocks were
            // solid still means what it meant.
            "space": "projected",
            "cell_height": 1.0
        }),
    )?;
    // A new volume has no blocks, so it does not need a tile set until the
    // author starts building. Keeping that empty state valid makes Tile Volume
    // addable from the editor instead of presenting a permanently disabled
    // menu item just because the engine cannot guess a project asset path.
    components.register_with_default::<TileVolumeComponent>(
        "Tile Volume",
        serde_json::json!({
            "tileset": "",
            "cells": [],
            "layer": 0,
            "variant_seed": 0
        }),
    )?;
    components.register_with_default::<VoxelWorldComponent>(
        "Voxel World",
        serde_json::json!({
            // A new world is a natural one built from the engine's own
            // blocks: continents, ranges, biomes, water and trees that look
            // like themselves, rather than three checkered layers.
            "generator": serde_json::to_value(VoxelGeneratorDocument::NaturalTerrain(
                NaturalTerrainDocument::with_builtin_blocks(),
            ))
            .expect("a generator serializes"),
            "blocks": BUILTIN_BLOCKS,
            "materials": [
                {
                    "voxel": 1,
                    "top": PROCEDURAL_TEXTURES[0].reference,
                    "side": PROCEDURAL_TEXTURES[0].reference,
                    "bottom": PROCEDURAL_TEXTURES[0].reference
                },
                {
                    "voxel": 2,
                    "top": PROCEDURAL_TEXTURES[0].reference,
                    "side": PROCEDURAL_TEXTURES[0].reference,
                    "bottom": PROCEDURAL_TEXTURES[0].reference
                },
                {
                    "voxel": 3,
                    "top": PROCEDURAL_TEXTURES[0].reference,
                    "side": PROCEDURAL_TEXTURES[0].reference,
                    "bottom": PROCEDURAL_TEXTURES[0].reference
                }
            ],
            "focus": [0, 0, 0],
            "render_radius": 2,
            "vertical_radius": 1,
            "layer": 0,
            "view": "blocks",
            "map_flood": null,
            "follow_camera": false,
            "variant_seed": 0,
            "edits": [],
            "normal_maps": {},
            "soft_edges": false,
            "map_water": null,
            "map_cliffs": false
        }),
    )?;
    Ok(())
}

/// `sindri.ui.text`, whose template is long enough to be its own function.
///
/// Long because the component is: a string, a face, a size, and then every
/// option an engine's text carries — a box to wrap and fit in, spacing, weight
/// and case, an outline, a shadow, a reveal. All of them are named here even
/// though all of them default, because the template is what the component *is*,
/// and a field missing from it is a row the panel cannot show and a thing an
/// author cannot reach.
fn register_ui_text(components: &mut ComponentSchemaRegistry) -> Result<(), SceneExtractError> {
    // Fields but no default: unlike a procedural texture, there is no
    // honest font the engine can invent, and the editor's font picker
    // supplies a project asset when text is added. The fields are still
    // named, because they are what the component *is* — without them a
    // panel showed two rows for a component with seven, and the same text
    // authored by hand and added by a button were different components.
    components.register_with_fields::<UiTextComponent>(
        "UI Text",
        serde_json::json!({
            "text": "Text",
            "font": "",
            // A share of the overlay, which is what a size is here. These were
            // 24 and 30 — the pixel counts this component used to hold — and
            // stayed behind when the unit changed, so the blank the editor
            // offered was a line twelve times taller than the screen.
            "font_size": 0.0667,
            "line_height": 0.0833,
            "color": [1.0, 1.0, 1.0, 1.0],
            "anchor": "center",
            "layer": 0,
            // No preview numbers: a template with no slots needs none, and
            // the editor's field row is where a designer adds them.
            "values": [],
            // Every option below is off, and off is what text did before the
            // option existed. They are named rather than left out because the
            // template is what the component *is*: a field missing here is a
            // row the panel cannot show and a thing an author cannot reach.
            "bounds": [0.0, 0.0],
            "wrap": "none",
            "line_align": "follow",
            "letter_spacing": 0.0,
            "bold": false,
            "italic": false,
            "case": "as_written",
            "visible": -1.0,
            "outline": { "width": 0.0, "color": [0.0, 0.0, 0.0, 1.0] },
            "shadow": {
                "offset": [0.0, 0.0],
                "color": [0.0, 0.0, 0.0, 1.0],
                "softness": 0.0
            },
            "auto_size": { "enabled": false, "min": 0.02 },
            "rich": false
        }),
    )?;
    // The world label: the same fields, in world units.
    two_d::register_world_text(components)?;
    Ok(())
}

/// Everything else a scene carries: how it navigates, how it collides, and what
/// it sounds like.
fn register_gameplay(components: &mut ComponentSchemaRegistry) -> Result<(), SceneExtractError> {
    // A fresh set of tags is empty rather than invented: the engine has no
    // opinion about what an entity is, and a tag it made up would be one a
    // query silently answered with.
    components.register_with_default::<TagsComponent>("Tags", serde_json::json!({ "tags": [] }))?;
    // Fields but no default, for the reason the occupant beside it has none: a
    // placement must name the stable ID of a grid that exists, and a guessed
    // one is a prop silently pinned to the wrong floor.
    components.register_with_fields::<GridPlacementComponent>(
        "Grid Placement",
        serde_json::json!({
            "grid": "",
            "cell": [0, 0],
            "offset": [0.0, 0.0],
            "footprint": [[0, 0]]
        }),
    )?;
    components.register_with_default::<GridNavigationComponent>(
        "Grid Navigation",
        serde_json::json!({ "walls": [], "max_step": 1.0 }),
    )?;
    // Fields but no default: an occupant must name the stable ID of the
    // grid it belongs to. Inventing one would create a valid-looking
    // component that cannot ever resolve, so the editor supplies a grid
    // that exists or does not offer the component.
    components.register_with_fields::<GridOccupantComponent>(
        "Grid Occupant",
        serde_json::json!({ "grid": "", "footprint": [[0, 0]] }),
    )?;
    super::physics_registry::register(components)?;
    // Fields but no default, for the reason the registry states: a blank
    // one would name the empty clip, and a button that adds a component the
    // engine then rejects is worse than no button. The editor's clip picker
    // supplies a project asset, as its font picker does for text.
    components.register_with_default::<crate::InputActionsComponent>(
        "Input Actions",
        serde_json::json!({ "actions": [] }),
    )?;
    components.register_with_fields::<AudioSourceComponent>(
        "Audio Source",
        serde_json::json!({
            "clip": "",
            "autoplay": false,
            "looping": false,
            "volume": 1.0,
            "bus": ""
        }),
    )?;
    Ok(())
}

mod two_d;

#[cfg(test)]
mod tests;

fn register_material(components: &mut ComponentSchemaRegistry) -> Result<(), SceneExtractError> {
    components.register_with_default::<crate::MaterialComponent>(
        "Material",
        serde_json::json!({"profile": "", "override_factors": false, "override_sidedness": false,
                           "base_color": [1.0, 1.0, 1.0, 1.0], "metallic": 0.0,
                           "roughness": 1.0, "emissive": [0.0, 0.0, 0.0], "sidedness": "inherit"}),
    )?;
    components.describe::<crate::MaterialComponent>([
        (
            "profile",
            sindri_core::FieldMeaning::Asset(sindri_core::AssetKind::Profile),
        ),
        ("base_color", sindri_core::FieldMeaning::Color),
        (
            "sidedness",
            sindri_core::FieldMeaning::choice(["inherit", "single", "double"]),
        ),
    ])?;
    Ok(())
}
