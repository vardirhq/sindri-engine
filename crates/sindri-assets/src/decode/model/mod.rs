//! Self-contained binary glTF models. No filesystem or GPU ownership.

mod animation;
mod collision;
mod geometry;
mod parse;
#[cfg(test)]
mod rigged_tests;
mod skin;
#[cfg(test)]
mod tests;

use super::TextureAsset;
pub use collision::{
    ModelCollisionError, ModelCollisionLimits, ModelCollisionMesh, ModelCollisionPart,
};

/// A reusable model, retaining authored node identities and local matrices.
#[derive(Clone, Debug)]
pub struct ModelAsset {
    pub nodes: Vec<ModelNode>,
    pub roots: Vec<usize>,
    pub meshes: Vec<ModelMesh>,
    pub materials: Vec<ModelMaterial>,
    pub textures: Vec<ModelTexture>,
    pub skins: Vec<ModelSkin>,
    pub animations: Vec<ModelAnimation>,
    /// Features intentionally ignored while importing.
    pub warnings: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct ModelNode {
    pub name: Option<String>,
    /// Column-major glTF local matrix, already Y-up.
    pub local_transform: [[f32; 4]; 4],
    /// The same placement in parts, which is what a clip moves. `None` for a
    /// node placed by a matrix, which no clip may move.
    pub rest: Option<ModelRest>,
    pub children: Vec<usize>,
    pub mesh: Option<usize>,
    /// The skin that moves its mesh. The node's own placement then counts for
    /// nothing: the joints say where every vertex goes.
    pub skin: Option<usize>,
}

/// A node's placement when nothing animates it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ModelRest {
    pub translation: [f32; 3],
    /// A quaternion, `x, y, z, w`.
    pub rotation: [f32; 4],
    pub scale: [f32; 3],
}

/// The nodes that move a mesh, and where each was when it was bound to it.
#[derive(Clone, Debug, PartialEq)]
pub struct ModelSkin {
    pub name: Option<String>,
    /// Node indices. A vertex names a joint by its place in this list.
    pub joints: Vec<usize>,
    /// For each joint, the matrix from the mesh's space into its own.
    pub inverse_bind: Vec<[[f32; 4]; 4]>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ModelAnimation {
    pub name: Option<String>,
    /// When its last key is, in seconds.
    pub duration: f32,
    pub channels: Vec<ModelChannel>,
}

/// One part of one node's placement over time.
#[derive(Clone, Debug, PartialEq)]
pub struct ModelChannel {
    pub node: usize,
    /// Increasing, in seconds, with one key each.
    pub times: Vec<f32>,
    pub keys: ModelKeys,
    /// Hold each key until the next, instead of moving between them.
    pub step: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ModelKeys {
    Translation(Vec<[f32; 3]>),
    /// Quaternions, `x, y, z, w`.
    Rotation(Vec<[f32; 4]>),
    Scale(Vec<[f32; 3]>),
}

const IDENTITY: [[f32; 4]; 4] = [
    [1.0, 0.0, 0.0, 0.0],
    [0.0, 1.0, 0.0, 0.0],
    [0.0, 0.0, 1.0, 0.0],
    [0.0, 0.0, 0.0, 1.0],
];

#[derive(Clone, Debug)]
pub struct ModelMesh {
    pub name: Option<String>,
    pub primitives: Vec<ModelPrimitive>,
}

#[derive(Clone, Debug)]
pub struct ModelPrimitive {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub uvs: Vec<[f32; 2]>,
    /// The four joints that move each vertex, as places in the skin's list,
    /// and their shares, which add to one. Both empty when no skin moves it.
    pub joints: Vec<[u16; 4]>,
    pub weights: Vec<[f32; 4]>,
    pub indices: ModelIndices,
    /// None means the glTF default material.
    pub material: Option<usize>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ModelIndices {
    U16(Vec<u16>),
    U32(Vec<u32>),
}

impl ModelIndices {
    pub fn to_u32(&self) -> Vec<u32> {
        match self {
            Self::U16(indices) => indices.iter().copied().map(u32::from).collect(),
            Self::U32(indices) => indices.clone(),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ModelMaterial {
    pub name: Option<String>,
    /// Linear RGBA, as specified by glTF (not sRGB bytes).
    pub base_color: [f32; 4],
    pub base_color_texture: Option<usize>,
    pub normal_texture: Option<usize>,
    pub normal_scale: f32,
    pub metallic_roughness_texture: Option<usize>,
    pub metallic: f32,
    pub roughness: f32,
    /// Linear RGB self-emission, independent of world lighting.
    pub emissive: [f32; 3],
    pub emissive_texture: Option<usize>,
    pub occlusion_texture: Option<usize>,
    pub occlusion_strength: f32,
    pub double_sided: bool,
    pub alpha_cutoff: Option<f32>,
}

impl Default for ModelMaterial {
    fn default() -> Self {
        Self {
            name: None,
            base_color: [1.0; 4],
            base_color_texture: None,
            normal_texture: None,
            normal_scale: 1.0,
            metallic_roughness_texture: None,
            metallic: 1.0,
            roughness: 1.0,
            emissive: [0.0; 3],
            emissive_texture: None,
            occlusion_texture: None,
            occlusion_strength: 1.0,
            double_sided: false,
            alpha_cutoff: None,
        }
    }
}

#[derive(Clone, Debug)]
pub struct ModelTexture {
    pub image: TextureAsset,
    /// glTF sampler enums, retained for GPU upload.
    pub wrap_s: u32,
    pub wrap_t: u32,
    pub mag_filter: Option<u32>,
    pub min_filter: Option<u32>,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct ModelAssetDecoder;

impl super::AssetDecoder for ModelAssetDecoder {
    type Asset = ModelAsset;

    fn decode(&self, bytes: crate::AssetBytes) -> Result<ModelAsset, super::AssetDecodeError> {
        parse::decode(&bytes)
    }
}
