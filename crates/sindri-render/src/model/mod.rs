//! Immutable imported geometry and retained node hierarchy, independent of assets.

mod faces;
mod gpu;
mod instance;
mod pipeline;
mod raycast;
mod rig;
#[cfg(test)]
mod rig_tests;
#[cfg(test)]
mod tests;
mod validate;

use std::sync::Arc;

use glam::Mat4;
use thiserror::Error;

pub use raycast::{TriangleCrossing, segment_triangle};
pub use rig::{
    ClipChannel, ClipKeys, ModelClip, ModelInfluence, ModelPose, ModelRig, ModelRigParts,
    ModelSkin, NodePlacement,
};

pub(crate) use gpu::ModelRenderer;
pub(crate) use gpu::{ModelDraw, ModelShadowDraw};

#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
#[repr(C)]
pub struct ModelVertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub uv: [f32; 2],
    /// Linear RGB the surface color is multiplied by, then how much of the
    /// surface's emission this vertex gives off. [`ModelVertex::PLAIN`] leaves
    /// both as the surface has them.
    pub color: [f32; 4],
}

impl ModelVertex {
    /// The vertex color that changes nothing.
    pub const PLAIN: [f32; 4] = [1.0; 4];
}

#[derive(Clone, Debug)]
pub enum ModelIndexData {
    U16(Vec<u16>),
    U32(Vec<u32>),
}

#[derive(Clone, Debug)]
pub struct ModelGeometry {
    pub vertices: Vec<ModelVertex>,
    pub indices: ModelIndexData,
    pub material: Option<usize>,
}

#[derive(Clone, Debug)]
pub struct ModelHierarchyNode {
    pub name: Option<String>,
    pub local_transform: Mat4,
    pub children: Vec<usize>,
    pub mesh: Option<usize>,
}

#[derive(Clone, Debug)]
pub struct ModelSurface {
    pub base_color: [f32; 4],
    pub texture: Option<usize>,
    pub normal_texture: Option<usize>,
    pub normal_scale: f32,
    pub metallic_roughness_texture: Option<usize>,
    pub metallic: f32,
    pub roughness: f32,
    /// Linear RGB self-emission; finite, nonnegative HDR values are allowed.
    pub emissive: [f32; 3],
    /// Colors `emissive` where the surface lights itself.
    pub emissive_texture: Option<usize>,
    /// How open each place is to light from all round, in the red channel.
    pub occlusion_texture: Option<usize>,
    pub occlusion_strength: f32,
    pub double_sided: bool,
    pub alpha_cutoff: Option<f32>,
}

impl Default for ModelSurface {
    fn default() -> Self {
        Self {
            base_color: [1.0; 4],
            texture: None,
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
pub struct ModelImage {
    pub width: u32,
    pub height: u32,
    /// RGBA bytes. Color views decode sRGB, and surface data views read linear.
    pub rgba: Vec<u8>,
    pub wrap_s: wgpu::AddressMode,
    pub wrap_t: wgpu::AddressMode,
    pub mag_filter: wgpu::FilterMode,
    pub min_filter: wgpu::FilterMode,
    /// How the texture's smaller copies are read when it is drawn small, or
    /// none to always read it at full size.
    pub mip_filter: Option<wgpu::MipmapFilterMode>,
}

/// Input at the asset/renderer boundary. One mesh contains multiple primitives.
#[derive(Clone, Debug, Default)]
pub struct ModelData {
    pub nodes: Vec<ModelHierarchyNode>,
    pub roots: Vec<usize>,
    pub meshes: Vec<Vec<ModelGeometry>>,
    pub surfaces: Vec<ModelSurface>,
    pub images: Vec<ModelImage>,
}

/// Validated immutable resource. Share one `Arc<RenderModel>` across instances.
#[derive(Debug)]
pub struct RenderModel {
    data: ModelData,
    image_owner: Option<Arc<Self>>,
    instances: Vec<ModelNodeInstance>,
    rig: Option<ModelRig>,
    /// Model-space box around every drawn vertex, in each node's placement.
    bounds: Option<(glam::Vec3, glam::Vec3)>,
}

/// A mesh ready to draw, in the model's space.
#[derive(Debug)]
pub(crate) struct PlacedMesh {
    pub mesh: usize,
    pub transform: Mat4,
    /// What moves its vertices, if a skin does.
    pub joints: Option<Vec<Mat4>>,
}

/// A model, and how it stands if not at rest.
#[derive(Clone, Copy, Debug)]
pub(crate) struct PosedModel<'a> {
    pub asset: &'a Arc<RenderModel>,
    pub pose: Option<&'a ModelPose>,
}

#[derive(Clone, Copy, Debug)]
pub struct ModelNodeInstance {
    pub node: usize,
    pub mesh: usize,
    /// Authored hierarchy accumulated in model space, without axis conversion.
    pub transform: Mat4,
}

impl RenderModel {
    pub fn new(data: ModelData) -> Result<Self, ModelRenderError> {
        Self::build(data, None, None)
    }

    /// A model whose nodes and joints can be posed. Without a pose it is
    /// drawn at rest.
    pub fn rigged(data: ModelData, parts: ModelRigParts) -> Result<Self, ModelRenderError> {
        let rig = ModelRig::new(&data, parts)?;
        Self::build(data, None, Some(rig))
    }

    /// Builds new geometry that uses the original model's images and samplers.
    /// Surface texture indices address the source's images.
    pub fn with_shared_images(
        data: ModelData,
        source: &Arc<Self>,
    ) -> Result<Self, ModelRenderError> {
        if !data.images.is_empty() {
            return Err(ModelRenderError::InvalidData(
                "a shared-image model cannot supply its own images".into(),
            ));
        }
        Self::build(data, Some(Arc::clone(Self::image_owner(source))), None)
    }

    fn build(
        data: ModelData,
        image_owner: Option<Arc<Self>>,
        rig: Option<ModelRig>,
    ) -> Result<Self, ModelRenderError> {
        let image_count = image_owner
            .as_ref()
            .map_or(data.images.len(), |source| source.data.images.len());
        validate::data(&data, image_count)?;
        let instances = validate::hierarchy(&data)?;
        let mut model = Self {
            data,
            image_owner,
            instances,
            rig,
            bounds: None,
        };
        model.bounds = model.posed_bounds(None);
        Ok(model)
    }

    fn image_owner(model: &Arc<Self>) -> &Arc<Self> {
        model.image_owner.as_ref().unwrap_or(model)
    }

    /// The model-space box around everything the model draws, each mesh
    /// placed by its node exactly as the renderer places it: what a caller
    /// tests against a view to skip a model nothing of which can be seen.
    /// `None` for a model with no vertices.
    #[must_use]
    pub const fn bounds(&self) -> Option<(glam::Vec3, glam::Vec3)> {
        self.bounds
    }

    /// The same box with the model in `pose`: a joint can carry a mesh well
    /// outside where it rests. It may be somewhat larger than what is drawn.
    #[must_use]
    pub fn posed_bounds(&self, pose: Option<&ModelPose>) -> Option<(glam::Vec3, glam::Vec3)> {
        self.placed(pose)
            .iter()
            .filter_map(|placed| match (&self.rig, &placed.joints) {
                (Some(rig), Some(joints)) => rig.skinned_bounds(placed.mesh, joints),
                _ => mesh_bounds(&self.data.meshes[placed.mesh], placed.transform),
            })
            .reduce(rig::joined)
    }

    #[must_use]
    pub const fn rig(&self) -> Option<&ModelRig> {
        self.rig.as_ref()
    }

    /// Every mesh the scene draws, where `pose` puts it, or at rest.
    pub(crate) fn placed(&self, pose: Option<&ModelPose>) -> Vec<PlacedMesh> {
        let Some(rig) = &self.rig else {
            let still = |instance: &ModelNodeInstance| PlacedMesh {
                mesh: instance.mesh,
                transform: instance.transform,
                joints: None,
            };
            return self.instances.iter().map(still).collect();
        };
        let nodes = rig.node_matrices(pose.unwrap_or_else(|| rig.rest()));
        self.instances
            .iter()
            .map(|instance| {
                let joints = rig
                    .node_skin(instance.node)
                    .and_then(|skin| rig.joint_matrices(skin, &nodes));
                PlacedMesh {
                    mesh: instance.mesh,
                    // Joints already place a skinned mesh in the model.
                    transform: if joints.is_some() {
                        Mat4::IDENTITY
                    } else {
                        nodes[instance.node]
                    },
                    joints,
                }
            })
            .collect()
    }

    pub const fn data(&self) -> &ModelData {
        &self.data
    }

    pub fn instances(&self) -> &[ModelNodeInstance] {
        &self.instances
    }
}

#[derive(Clone, Debug, Error, PartialEq, Eq)]
pub enum ModelRenderError {
    #[error("invalid imported model: {0}")]
    InvalidData(String),
    #[error("imported model transform must be finite and invertible")]
    InvalidTransform,
    #[error("imported model exceeds GPU limits: {0}")]
    DeviceLimit(String),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ModelCacheStats {
    pub resident_models: usize,
    pub uploads: u64,
    pub draws: u64,
}

fn mesh_bounds(mesh: &[ModelGeometry], transform: Mat4) -> Option<(glam::Vec3, glam::Vec3)> {
    mesh.iter()
        .flat_map(|primitive| &primitive.vertices)
        .map(|vertex| transform.transform_point3(glam::Vec3::from_array(vertex.position)))
        .map(|point| (point, point))
        .reduce(rig::joined)
}
