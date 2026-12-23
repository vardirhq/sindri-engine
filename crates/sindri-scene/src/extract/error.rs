//! What can stop a world being turned into a frame.

use sindri_core::{ComponentRegistryError, SpriteRefError, TileSetError};
use sindri_render::{FramePlanError, TextError, TransparentOrderError, UvRectError};
use thiserror::Error;

use crate::{AnimationError, EnvironmentError, TileGridError, TileVolumeError, TilemapError};

#[derive(Debug, Error)]
pub enum SceneExtractError {
    #[error(transparent)]
    Material(#[from] crate::RenderMaterialError),
    #[error("model asset '{0}' is not loaded and bound")]
    MissingModel(sindri_core::AssetId),
    #[error("voxel model {0} needs opaque geometry within the unit cell")]
    InvalidVoxelModel(sindri_core::AssetId),
    #[error(transparent)]
    Mesh(#[from] sindri_render::MeshGeometryError),
    #[error(transparent)]
    Model(#[from] sindri_render::ModelRenderError),
    #[error(transparent)]
    Components(#[from] ComponentRegistryError),
    #[error(transparent)]
    Environment(#[from] EnvironmentError),
    #[error(transparent)]
    Light(#[from] crate::LightError),
    #[error("surroundings {0}")]
    Surroundings(#[from] crate::SurroundingsError),
    #[error(transparent)]
    Frame(#[from] FramePlanError),
    #[error(transparent)]
    TransparentOrder(#[from] TransparentOrderError),
    #[error("the scene draws in the world but has no authored camera")]
    MissingWorldCamera,
    #[error("the scene contains more than one authored world camera")]
    MultipleWorldCameras,
    #[error("camera distance scale must be finite and greater than zero")]
    InvalidCameraDistanceScale,
    #[error("camera pan and focus must be finite")]
    InvalidCameraPan,
    #[error("a sprite's color transform must be finite")]
    InvalidColorTransform,
    #[error("a sprite's shader parameters must be finite")]
    InvalidShaderParams,
    #[error("a sprite's size and offset must be finite")]
    InvalidSpritePlacement,
    #[error(transparent)]
    Light2d(#[from] crate::Light2dError),
    #[error(transparent)]
    Shadow2d(#[from] crate::Shadow2dError),
    #[error(transparent)]
    UvRect(#[from] UvRectError),
    #[error(transparent)]
    Animation(#[from] AnimationError),
    #[error(transparent)]
    Tilemap(#[from] TilemapError),
    #[error(transparent)]
    TileGrid(#[from] TileGridError),
    #[error(transparent)]
    TileVolume(#[from] TileVolumeError),
    #[error(transparent)]
    TileSet(#[from] TileSetError),
    #[error("a tile volume has no tile grid on the same entity")]
    MissingTileGrid,
    #[error("tile set `{0}` has not been bound")]
    UnboundTileSet(String),
    #[error("tile `{tile}` does not exist in tile set `{tile_set}`")]
    UnknownTile { tile_set: String, tile: String },
    #[error(transparent)]
    SpriteRef(#[from] SpriteRefError),
    #[error(transparent)]
    Text(#[from] TextError),
    #[error(transparent)]
    VoxelRender(#[from] crate::VoxelRenderError),
    #[error(
        "voxel residency radius {horizontal}x{vertical} exceeds the supported maximum {maximum}"
    )]
    VoxelRadiusTooLarge {
        horizontal: u32,
        vertical: u32,
        maximum: u32,
    },
    #[error("voxel height variation {variation} exceeds the supported maximum {maximum}")]
    VoxelHeightVariationTooLarge { variation: u32, maximum: u32 },
    #[error("voxel generator `{field}` must be {requirement}")]
    VoxelGeneratorField {
        field: String,
        requirement: &'static str,
    },
    #[error("voxel materials must use unique non-air IDs")]
    InvalidVoxelMaterials,
    #[error("voxel generator references material ID {0}, but the component does not define it")]
    MissingVoxelMaterial(u16),
    #[error("no block called `{0}` in the world's block set")]
    UnknownVoxelBlock(String),
    #[error("block `{block}` has no art for its {face} face or the face opposite it")]
    VoxelBlockWithoutFace { block: String, face: &'static str },
    #[error(
        "block `{block}`'s animation frame `{frame}` is not the same size on the same texture as its first frame"
    )]
    VoxelAnimationFrame { block: String, frame: String },
    #[error("block set `{0}` holds more blocks than a voxel world can number")]
    TooManyVoxelBlocks(String),
    #[error("{0}")]
    InvalidMapWater(String),
    #[error("the viewport is too large for text rendering")]
    TextViewport(#[from] std::num::TryFromIntError),
}
