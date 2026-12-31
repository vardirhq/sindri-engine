//! The seam between a simulated world and a drawn frame.
//!
//! `sindri-render` and `sindri-grid` deliberately know nothing about worlds,
//! components, or scenes, and `sindri-core` knows nothing about drawing or
//! grid gameplay. This crate owns the built-in `sindri.*` component schemas and
//! adapts a world into the derived forms those neutral crates consume: ordered
//! render frames and validated navigation snapshots.

mod animation;
mod audio;
mod built_mesh;
mod camera_control;
mod camera_math;
mod camera_orbit;
mod characters;
mod characters3d;
mod collider_scale3d;
mod collision_outline;
mod components;
pub(crate) mod effects;
mod extent;
mod extract;
mod generation;
mod input_actions;
mod light_field;
mod model_animation;
mod model_collision3d;
mod model_convex_collision3d;
mod navigation;
mod occlusion;
mod physics;
mod physics3d;
mod physics_joints;
mod physics_joints3d;
mod physics_material;
mod physics_reads;
mod physics_sync;
mod physics_sync3d;
mod placement;
mod render_material;
pub(crate) mod screen_ui;
mod sequence;
mod shape_gizmos;
mod sprite_shaders;
mod terrain_corners;
mod terrain_paint;
mod textures;
mod tile_chunk;
mod tile_surface;
mod tilemap_collision;
mod tilesets;
mod voxel_body3d;
mod voxel_collision3d;
mod voxel_render;

pub use animation::{
    AnimationClip, AnimationError, ClipEvent, SpriteAnimationComponent, SpriteAnimations,
};
pub use audio::AudioSourceComponent;
pub use camera_control::{
    clear_camera_bounds, clear_camera_follow, raise_camera_trauma, set_camera_bounds,
    set_camera_dead_zone, set_camera_follow_offset, set_camera_follow_target, set_camera_max_speed,
    set_camera_orthographic_size, set_camera_perspective_fov, set_camera_shake,
    set_camera_smoothing,
};
pub use camera_math::camera_rotation_from_look_at;
pub use camera_orbit::{
    CameraOrbitError, clear_camera_orbit, set_camera_orbit, set_camera_orbit_collision,
    set_camera_orbit_offset, set_camera_orbit_smoothing, update_orbit_cameras,
};
pub use characters::{Character2dComponent, CharacterMotions2d, CharacterRequests2d};
pub use characters3d::{Character3dComponent, CharacterMotions3d, CharacterRequests3d};
pub use collider_scale3d::ColliderScaleError3d;
pub use collision_outline::{CollisionShapes, collision_shapes};
pub use components::{
    BiomeDocument, BorderSide, CameraBehaviorComponent, CameraBounds, CameraComponent, CameraFit,
    CameraFollow, CameraLookAhead, CameraOrbitComponent, CameraShake, EnvironmentAmbientOcclusion,
    EnvironmentBloom, EnvironmentComponent, EnvironmentError, EnvironmentFog,
    EnvironmentPostProcess, EnvironmentShadows, EnvironmentToneMapping, GridNavigationComponent,
    GridOccupantComponent, GridPlacementComponent, GridWallDocument, ImageDraw, LightComponent,
    LightError, LightKind, MaskInteraction, MaterialComponent, MeshComponent, MeshPrimitive,
    ModelComponent, NaturalTerrainDocument, RoomReflectionComponent, ShapeComponent, ShapeGeometry,
    SkyComponent, SpriteColorTransform, SpriteComponent, SpriteMaskComponent, Sun,
    SurroundingsError, TextComponent, TileCellDocument, TileDraw, TileGridComponent, TileGridError,
    TileProjection, TileSpace, TileVolumeComponent, TileVolumeError, TileVolumeIndex,
    TilemapComponent, TilemapError, UiAnchor, UiFill, UiFillEdge, UiGradientKind, UiImageComponent,
    UiShapeBlend, UiShapeComponent, UiShapeGradient, UiShapeKind, UiShapeShadow, UiTextAutoSize,
    UiTextCase, UiTextComponent, UiTextLineAlign, UiTextOutline, UiTextShadow, UiTextWrap,
    VoxelBlock, VoxelEdit, VoxelGeneratorDocument, VoxelMapFlood, VoxelMapWater,
    VoxelMaterialDocument, VoxelView, VoxelWorldComponent, add_camera_trauma, cell_to_local_in,
    default_sun_transform, environment_of, environments_in, light_direction, lights_in, sun_in,
    ui_text_template, update_camera_behaviors, update_camera_behaviors_with_viewport,
};
pub use components::{
    EnvironmentClouds2d, EnvironmentLighting2d, FloatingOriginComponent, Light2dComponent,
    Light2dError, Light2dOccluderComponent, MapWallsComponent, OccluderShape, Placement,
    ScatterComponent, ScatterError, ScatterRule, ScatterSite, Shadow2dComponent, Shadow2dError,
    Sight2dComponent, Site, SitePiece, WakeComponent, scatter_placements, scatter_sites,
    unwalkable_runs,
};
pub use effects::{
    EffectBurstComponent, Effects2d, EmissionShape, Fleck, FleckLie, FleckLight, FrameOrder,
    Landing, ParticleBlend, ParticleSpace, ParticlesComponent, ParticlesError, Surface,
};
pub use extent::WorldExtent;
pub use extract::{
    CameraView, ExtractProblem, GraphicsQuality, LightingQuality, OverlayPlacement, OverlayView,
    QUALITY_BOARD, QUALITY_REQUEST_BOARD, SceneExtractError, SceneExtractor, SceneRuntime,
    UiCanvas, ViewCamera, VoxelGround, VoxelWorldHit, WorldLine, WorldProjection,
    overlay_for_viewport, overlay_in_scene, pan_for_drag, referenced_models, voxel_space,
    world_camera_of,
};
pub use input_actions::InputActionsComponent;
pub use model_animation::{ModelAnimationComponent, ModelAnimations};

/// The component kinds an entity may hold several of as named parts
/// (`sindri.light2d#halo`), because the scene draws and steps every part of
/// them. Editors offer a second of one of these, and only these.
pub const PART_KINDS: [&str; 2] = [
    <Light2dComponent as sindri_core::SceneComponent>::TYPE_NAME,
    <ParticlesComponent as sindri_core::SceneComponent>::TYPE_NAME,
];
pub use built_mesh::{BuiltMeshes, MeshBuildError, MeshBuilder};
pub use light_field::LightField2d;
pub use model_collision3d::{
    ModelCollider3dComponent, ModelCollisionBindings3d, ModelCollisionGeometry3d,
};
pub use model_convex_collision3d::{ModelConvexCollider3dComponent, ModelConvexGeometry3d};
pub use navigation::{GridNavigationError, GridPlacement, WorldGridNavigation};
pub use occlusion::{
    OcclusionError, OcclusionFinding, OcclusionProbe, OcclusionReport, sweep_occlusion,
};
pub use physics::{
    Collider2dComponent, LAYER_LIMIT, OneWay2dComponent, PhysicsWorld2dComponent,
    RigidBody2dComponent, RigidBodyKind, collision_layers, layer_bit,
};
pub use physics_joints::{
    DistanceJoint2dComponent, HingeJoint2dComponent, SliderJoint2dComponent, SpringJoint2dComponent,
};
pub use physics_joints3d::DistanceJoint3dComponent;
pub use physics_material::{
    PhysicsMaterial2dComponent, PhysicsMaterial3dComponent, PhysicsMaterialError,
    PhysicsMaterialSources, physics_material_profile, referenced_physics_materials,
};
pub use physics_sync::{PhysicsSyncError, ScenePhysics2d};
pub use physics_sync3d::ScenePhysics3d;
pub use physics3d::{
    Collider3dComponent, PhysicsWorld3dComponent, RigidBody3dComponent, VoxelCollider3dComponent,
};
pub use placement::{
    GridPlacementError, GridSurfaces, blocking_step_ahead, nearest_cell, resolve_grid_placements,
    standing_depth,
};
pub use screen_ui::{
    SafeArea, ScreenExtent, ScreenRect, ScreenUi, UiAlignSelf, UiBoxComponent, UiButtonComponent,
    UiCaret, UiDirection, UiDropdownComponent, UiGridComponent, UiHierarchy, UiInput, UiLayoutBox,
    UiLayoutChild, UiLayoutComponent, UiOptionComponent, UiPlaced, UiScrollComponent, UiSides,
    UiSliderComponent, UiSliderOrientation, UiTextInputComponent, UiTextSizes, UiToggleComponent,
    UiTrack, dropdown_options, measure_ui_text, measure_ui_text_on,
};
pub use sequence::{
    Axis, Cue, CueFired, CueSound, EASINGS, Key, Property, Sequence, SequenceComponent,
    SequenceError, SequenceStep, Sequences, Step, TRANSFORM_PROPERTIES, Track, easing, pose,
    referenced_sounds, resolve, top_level,
};
pub use shape_gizmos::{GizmoKind, GizmoStroke, ShapeGizmo, placed_collider3d, shape_gizmos};
pub use sindri_physics::ConvexHullError3d as ModelConvexGeometryError3d;
pub use sindri_physics::TriangleMeshError3d as ModelCollisionGeometryError3d;
/// The shapes a collider is made of, which the editor draws and resizes.
pub use sindri_physics::{Collider2d, Collider3d, ColliderShape2d, ColliderShape3d, PhysicsPose3d};
pub use sprite_shaders::{
    SHADER_NAMING_COMPONENTS, SpriteShaderBindings, referenced_sprite_shaders,
    unresolved_sprite_shaders,
};
pub use terrain_corners::paint_corner;
pub use terrain_paint::{TerrainBindings, TerrainPaintError, paint_terrain, terrain_bindings};
pub use textures::{
    FONT_NAMING_COMPONENTS, PROCEDURAL_TEXTURES, ProceduralTexture, SheetBindError, SliceBorder,
    TEXTURE_NAMING_COMPONENTS, TextureBindings, referenced_fonts, referenced_sheets,
    referenced_textures, unresolved_sprites, unresolved_textures,
};
pub use tile_chunk::{TILE_CHUNK_SIZE, TileChunkCoord, TileChunkStore};
pub use tile_surface::{TileSurfaceError, TileSurfaces};
pub use tilemap_collision::{TilemapCollider2dComponent, TilemapCollisionError};
pub use voxel_body3d::{VoxelBody3dComponent, voxel_body_pieces};
pub use voxel_collision3d::{
    SceneVoxelCollision3d, VoxelCollisionBudget3d, VoxelCollisionError3d, VoxelCollisionReport3d,
    VoxelCollisionSection3d, VoxelCollisionSettings3d, VoxelCollisionWorld3d,
};

pub mod picking;
pub mod voxel;
pub use voxel::{VoxelError, VoxelFace, VoxelHit, cube_faces, face_quad, pick};
pub use voxel_render::{
    CompiledVoxelBatch, CompiledVoxelSection, VoxelRenderBridge, VoxelRenderError,
    VoxelRenderStats, VoxelTexture, VoxelTextureSource, compile_block_mesh,
};

pub use tilesets::{
    TileSetBindings, referenced_tile_sets, tile_set_models, tile_set_sheets, tile_set_textures,
};

pub use render_material::{
    RenderMaterialError, RenderMaterialSources, ResolvedRenderMaterial,
    referenced_render_materials, render_material_profile, render_material_template,
};
