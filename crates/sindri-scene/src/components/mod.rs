//! The component types a scene may hold.
//!
//! One file per component family. A new component is a file here, its
//! re-export below, a schema registration in `SceneExtractor::new`, and
//! whatever `extract/` needs to draw it — and no existing file grows.
//!
//! The families are also where a scene's two kinds of entity come from. A
//! `sindri.ui.*` component draws on the viewport and knows nothing about a
//! camera; everything else is in the world. Nothing declares which kind an
//! entity is, because carrying one of these components already says it.

mod camera;
mod camera_confine;
mod camera_look_ahead;
mod camera_orbit;
mod environment;
mod environment_check;
mod floating_origin;
mod grid;
mod light;
mod light2d;
mod map_walls;
mod material;
mod mesh;
mod model;
mod scatter;
mod scatter_sites;
mod shadow2d;
mod sight2d;
mod sphere;
mod sprite;
mod sprite_mask;
mod surroundings;
mod tile_volume;
mod tilemap;
mod ui;
mod ui_shape;
mod ui_text_options;
pub mod ui_text_template;
mod wake;
pub use wake::WakeComponent;
mod voxel_terrain;
mod voxel_world;
mod world_text;

pub use camera::{
    CameraBehaviorComponent, CameraBounds, CameraComponent, CameraFit, CameraFollow,
    CameraLookAhead, CameraShake, add_camera_trauma, update_camera_behaviors,
    update_camera_behaviors_with_viewport,
};
pub use camera_orbit::CameraOrbitComponent;
pub use environment::{
    EnvironmentAmbientOcclusion, EnvironmentBloom, EnvironmentComponent, EnvironmentFog,
    EnvironmentPostProcess, EnvironmentShadows, EnvironmentToneMapping, environment_of,
    environments_in,
};
pub use environment_check::EnvironmentError;
pub use floating_origin::FloatingOriginComponent;
pub use grid::{
    GridNavigationComponent, GridOccupantComponent, GridPlacementComponent, GridWallDocument,
};
pub use light::{
    LightComponent, LightError, LightKind, Sun, default_sun_transform, light_direction, lights_in,
    sun_in,
};
pub use light2d::{
    EnvironmentClouds2d, EnvironmentLighting2d, Light2dComponent, Light2dError,
    Light2dOccluderComponent, OccluderShape, outline,
};
pub use map_walls::{MOST_WALL_REACH, MapWallsComponent, unwalkable_runs};
pub use material::MaterialComponent;
pub(crate) use mesh::SurfaceMesh;
pub use mesh::{MeshComponent, MeshPrimitive};
pub use model::ModelComponent;
pub use scatter::{
    MOST_REACH as MOST_SCATTER_REACH, MOST_SPACING as MOST_SCATTER_SPACING, Placement,
    ScatterComponent, ScatterError, ScatterRule, placements as scatter_placements,
};
pub use scatter_sites::{ScatterSite, Site, SitePiece, sites as scatter_sites};
pub use shadow2d::{Shadow2dComponent, Shadow2dError};
pub use sight2d::Sight2dComponent;
pub use sprite::{ImageDraw, SpriteColorTransform, SpriteComponent};
pub use sprite_mask::{MaskInteraction, SpriteMaskComponent};
pub use surroundings::{RoomReflectionComponent, SkyComponent, SurroundingsError};
pub use tile_volume::{
    TileCellDocument, TileGridComponent, TileGridError, TileSpace, TileVolumeComponent,
    TileVolumeError, TileVolumeIndex, cell_to_local_in,
};
pub use tilemap::{TileDraw, TileProjection, TilemapComponent, TilemapError};
pub use ui::{UiAnchor, UiFill, UiFillEdge, UiImageComponent, UiTextComponent};
pub use ui_shape::{
    BorderSide, ShapeComponent, ShapeGeometry, UiGradientKind, UiShapeBlend, UiShapeComponent,
    UiShapeGradient, UiShapeKind, UiShapeShadow,
};
pub use ui_text_options::{
    UiTextAutoSize, UiTextCase, UiTextLineAlign, UiTextOutline, UiTextShadow, UiTextWrap,
};
pub use voxel_terrain::{BiomeDocument, NaturalTerrainDocument};
pub use voxel_world::{
    VoxelBlock, VoxelEdit, VoxelGeneratorDocument, VoxelMapFlood, VoxelMapWater,
    VoxelMaterialDocument, VoxelView, VoxelWorldComponent,
};
pub use world_text::TextComponent;

/// The tint a component that does not name one draws with.
///
/// Shared rather than repeated per component so that "no tint" means the same
/// thing everywhere it can be left out.
/// Nothing at all: the default fill, because most of what a shape draws is an
/// outline and a filled panel is the exception.
pub(super) const fn transparent() -> [f32; 4] {
    [0.0, 0.0, 0.0, 0.0]
}

pub(super) const fn opaque_white() -> [f32; 4] {
    [1.0, 1.0, 1.0, 1.0]
}
