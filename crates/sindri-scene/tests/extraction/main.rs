//! Headless coverage for world-to-frame extraction.
//!
//! Everything here runs without a GPU: a scene is loaded into a world,
//! the world is extracted, and the resulting passes are inspected
//! directly. One file per thing being extracted.

mod animation;
mod assets;
mod baked_volume;
mod built_meshes;
mod cameras;
mod canvas;
mod culling;
mod flecks;
mod lights_2d;
mod material;
mod material_profiles;
mod model_animation;
mod models;
mod nine_slice;
mod normals;
mod passes;
mod points;
mod retained_meshes;
mod shadows_2d;
mod sprite_masks;
mod sprite_shaders;
mod sprites;
mod standing_on_ground;
mod support;
mod surroundings;
mod text;
mod textures;
mod tile_volume;
mod tilemap;
mod tolerance;
mod ui;
mod variants;
mod view;
mod voxel_blocks;
mod voxel_map;
mod voxel_models;
mod voxel_surfaces;
mod voxel_world;
mod world_text;
