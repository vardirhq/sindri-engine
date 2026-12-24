//! Asset-to-render conversion at the public facade, outside both foundations.

mod rig;

use std::sync::Arc;

use sindri_assets::{ModelAsset, ModelIndices};
use sindri_render::{
    ModelData, ModelGeometry, ModelHierarchyNode, ModelImage, ModelIndexData, ModelRenderError,
    ModelSurface, ModelVertex, RenderModel,
};

#[derive(Debug)]
pub struct PreparedModel {
    pub resource: Arc<RenderModel>,
    /// Hosts must report these alongside the logical asset ID.
    pub warnings: Vec<String>,
}

/// Converts one decoded asset. Share the returned resource across entities.
pub fn prepare(asset: ModelAsset) -> Result<PreparedModel, ModelRenderError> {
    let rig = rig::parts(&asset);
    let mut meshes = Vec::new();
    for mesh in asset.meshes {
        let mut primitives = Vec::new();
        for primitive in mesh.primitives {
            if primitive.positions.len() != primitive.normals.len()
                || primitive.positions.len() != primitive.uvs.len()
            {
                return Err(ModelRenderError::InvalidData(
                    "model vertex attribute counts differ".into(),
                ));
            }
            let vertices = primitive
                .positions
                .into_iter()
                .zip(primitive.normals)
                .zip(primitive.uvs)
                .map(|((position, normal), uv)| ModelVertex {
                    position,
                    normal,
                    uv,
                    color: ModelVertex::PLAIN,
                })
                .collect();
            primitives.push(ModelGeometry {
                vertices,
                indices: match primitive.indices {
                    ModelIndices::U16(indices) => ModelIndexData::U16(indices),
                    ModelIndices::U32(indices) => ModelIndexData::U32(indices),
                },
                material: primitive.material,
            });
        }
        meshes.push(primitives);
    }
    let nodes = asset
        .nodes
        .into_iter()
        .map(|node| ModelHierarchyNode {
            name: node.name,
            local_transform: glam::Mat4::from_cols_array_2d(&node.local_transform),
            children: node.children,
            mesh: node.mesh,
        })
        .collect();
    let surfaces = asset
        .materials
        .into_iter()
        .map(|material| ModelSurface {
            base_color: material.base_color,
            texture: material.base_color_texture,
            normal_texture: material.normal_texture,
            normal_scale: material.normal_scale,
            metallic_roughness_texture: material.metallic_roughness_texture,
            metallic: material.metallic,
            roughness: material.roughness,
            emissive: material.emissive,
            emissive_texture: material.emissive_texture,
            occlusion_texture: material.occlusion_texture,
            occlusion_strength: material.occlusion_strength,
            double_sided: material.double_sided,
            alpha_cutoff: material.alpha_cutoff,
        })
        .collect();
    let images = asset
        .textures
        .into_iter()
        .map(|texture| {
            Ok(ModelImage {
                width: texture.image.width(),
                height: texture.image.height(),
                rgba: texture.image.rgba8().to_vec(),
                wrap_s: wrap(texture.wrap_s)?,
                wrap_t: wrap(texture.wrap_t)?,
                mag_filter: filter(texture.mag_filter)?,
                min_filter: filter(texture.min_filter)?,
                mip_filter: mip_filter(texture.min_filter),
            })
        })
        .collect::<Result<Vec<_>, ModelRenderError>>()?;
    let data = ModelData {
        nodes,
        roots: asset.roots,
        meshes,
        surfaces,
        images,
    };
    Ok(PreparedModel {
        resource: Arc::new(match rig {
            Some(parts) => RenderModel::rigged(data, parts)?,
            None => RenderModel::new(data)?,
        }),
        warnings: asset.warnings,
    })
}

fn wrap(value: u32) -> Result<sindri_gpu::wgpu::AddressMode, ModelRenderError> {
    match value {
        10497 => Ok(sindri_gpu::wgpu::AddressMode::Repeat),
        33071 => Ok(sindri_gpu::wgpu::AddressMode::ClampToEdge),
        33648 => Ok(sindri_gpu::wgpu::AddressMode::MirrorRepeat),
        _ => Err(ModelRenderError::InvalidData(format!(
            "unsupported texture wrap mode {value}"
        ))),
    }
}

fn filter(value: Option<u32>) -> Result<sindri_gpu::wgpu::FilterMode, ModelRenderError> {
    match value {
        Some(9728 | 9984 | 9986) => Ok(sindri_gpu::wgpu::FilterMode::Nearest),
        None | Some(9729 | 9985 | 9987) => Ok(sindri_gpu::wgpu::FilterMode::Linear),
        Some(value) => Err(ModelRenderError::InvalidData(format!(
            "unsupported texture filter {value}"
        ))),
    }
}

/// The half of a glTF minification filter that says how smaller copies are
/// read. A texture that names no filter leaves it to the engine, which is the
/// common case and wants the smooth answer; naming plain nearest or linear
/// asks for the full-size image alone.
fn mip_filter(value: Option<u32>) -> Option<sindri_gpu::wgpu::MipmapFilterMode> {
    match value {
        Some(9728 | 9729) => None,
        Some(9984 | 9985) => Some(sindri_gpu::wgpu::MipmapFilterMode::Nearest),
        _ => Some(sindri_gpu::wgpu::MipmapFilterMode::Linear),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sindri_assets::ModelMaterial;

    #[test]
    fn a_texture_that_names_no_filter_is_drawn_smoothly_from_far_away() {
        use sindri_gpu::wgpu::MipmapFilterMode::{Linear, Nearest};
        for (authored, expected) in [
            (None, Some(Linear)),
            (Some(9987), Some(Linear)),
            (Some(9986), Some(Linear)),
            (Some(9985), Some(Nearest)),
            (Some(9984), Some(Nearest)),
            (Some(9729), None),
            (Some(9728), None),
        ] {
            assert_eq!(mip_filter(authored), expected, "{authored:?}");
        }
    }

    #[test]
    fn preparing_models_preserves_authored_emission() {
        let asset = ModelAsset {
            nodes: vec![],
            roots: vec![],
            meshes: vec![],
            textures: vec![],
            skins: vec![],
            animations: vec![],
            warnings: vec![],
            materials: vec![ModelMaterial {
                emissive: [0.1, 0.4, 0.8],
                ..Default::default()
            }],
        };
        let prepared = prepare(asset).unwrap();
        assert!(
            prepared.resource.data().surfaces[0]
                .emissive
                .into_iter()
                .zip([0.1, 0.4, 0.8])
                .all(|(a, b)| (a - b).abs() < f32::EPSILON)
        );
    }
}
