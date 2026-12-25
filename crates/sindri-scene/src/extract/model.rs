use std::{collections::BTreeSet, sync::Arc};

use sindri_core::{AssetId, EntityId, SceneComponent, World};
use sindri_render::{
    ExtractedFrame, FrameCamera, FrameCommand, FramePass, ModelPose, RenderLayer, RenderModel,
    RenderStage,
};

use super::{SceneExtractError, SceneExtractor, camera::ResolvedCameras, transform_matrix};
use crate::built_mesh::BUILT_SURFACE;
use crate::{ModelCollider3dComponent, ModelComponent, ModelConvexCollider3dComponent};

/// Every render or collision model named by the world, including inactive entities.
///
/// Hosts and the exporter load once per logical ID. Component validation
/// reports malformed references before this discovery is used.
pub fn referenced_models(world: &World) -> BTreeSet<String> {
    world
        .entities()
        .flat_map(|(_, data)| {
            [
                ModelComponent::TYPE_NAME,
                ModelCollider3dComponent::TYPE_NAME,
                ModelConvexCollider3dComponent::TYPE_NAME,
            ]
            .into_iter()
            .filter_map(|name| data.components.get(name))
        })
        .filter_map(|payload| payload.get("asset"))
        .filter_map(serde_json::Value::as_str)
        .map(str::to_owned)
        .collect()
}

impl SceneExtractor {
    /// Binds a resource once; every entity with this asset shares its geometry.
    pub fn bind_model(&mut self, id: AssetId, model: Arc<RenderModel>) -> Option<Arc<RenderModel>> {
        self.models.insert(id, model)
    }

    /// The model bound to `id`.
    #[must_use]
    pub fn model(&self, id: &AssetId) -> Option<&Arc<RenderModel>> {
        self.models.get(id)
    }

    /// Whether `id` is bound.
    #[must_use]
    pub fn has_model(&self, id: &AssetId) -> bool {
        self.models.contains_key(id)
    }

    /// Releases the binding. Existing frame packets keep their resource alive.
    pub fn unbind_model(&mut self, id: &AssetId) -> Option<Arc<RenderModel>> {
        self.models.remove(id)
    }

    pub(super) fn push_models(
        &self,
        world: &World,
        cameras: &ResolvedCameras,
        culling: Option<&super::frustum::Culling>,
        animations: Option<&crate::ModelAnimations>,
        frame: &mut ExtractedFrame,
    ) -> Result<(), SceneExtractError> {
        for (entity, component) in self.components.query::<ModelComponent>(world)? {
            let Some(asset) = self.models.get(&component.asset) else {
                // An editor draws the rest of the scene while a model loads,
                // or when its file will not; a game binds every model first.
                let error = SceneExtractError::MissingModel(component.asset.clone());
                if self.tolerant() {
                    self.record(entity, ModelComponent::TYPE_NAME, &error);
                    continue;
                }
                return Err(error);
            };
            let pose = self.model_pose(world, entity, asset, animations)?;
            self.push_model(
                world,
                DrawnModel {
                    entity,
                    named: ModelComponent::TYPE_NAME,
                    asset,
                    pose,
                    layer: component.layer,
                    occluded_color: component.occluded_color,
                    glow: None,
                },
                cameras,
                culling,
                frame,
            )?;
        }
        Ok(())
    }

    /// Draws one model where its entity is, whether it came from a file or a
    /// script built it.
    pub(super) fn push_model(
        &self,
        world: &World,
        drawn: DrawnModel<'_>,
        cameras: &ResolvedCameras,
        culling: Option<&super::frustum::Culling>,
        frame: &mut ExtractedFrame,
    ) -> Result<(), SceneExtractError> {
        let camera = cameras.world.ok_or(SceneExtractError::MissingWorldCamera)?;
        let model = transform_matrix(world.world_transform(drawn.entity).unwrap_or_default());
        // Shrunk to nothing, it has nothing to draw, as in the renderer. A
        // transform that is not finite is still an error.
        if model.is_finite() && model.determinant().abs() < 1e-12 {
            return Ok(());
        }
        if !model.is_finite() {
            let error = sindri_render::ModelRenderError::InvalidTransform;
            if self.tolerant() {
                self.record(drawn.entity, drawn.named, &error);
                return Ok(());
            }
            return Err(error.into());
        }
        // A model wholly out of view, and out of the light's while shadows
        // are on, is not drawn. Its silhouette goes with it.
        let bounds = match &drawn.pose {
            Some(pose) => drawn.asset.posed_bounds(Some(pose)),
            None => drawn.asset.bounds(),
        };
        let culled = match (culling, bounds) {
            (Some(culling), Some((min, max))) => culling.decide(model, min, max),
            _ => super::frustum::Culled::Seen,
        };
        if culled == super::frustum::Culled::Dropped {
            return Ok(());
        }
        let mut pass = FramePass::new(
            RenderStage::Opaque3d,
            RenderLayer(drawn.layer),
            FrameCamera {
                view_projection: camera.view_projection,
                position: camera.view.inverse().transform_point3(glam::Vec3::ZERO),
            },
            FrameCommand::Model {
                model,
                asset: Arc::clone(drawn.asset),
                pose: drawn.pose.map(Arc::new),
            },
        );
        if !self.apply_material(world, drawn.entity, &mut pass)? {
            return Ok(());
        }
        if let Some(glow) = drawn.glow {
            pass.material.get_or_insert(BUILT_SURFACE).emissive = glow;
        }
        if culled == super::frustum::Culled::ShadowOnly {
            // Out of sight: it only casts, and has no silhouette to draw.
            pass.shadow_only = true;
            frame.push(pass);
            return Ok(());
        }
        if let Some(color) = drawn.occluded_color {
            // Draw against terrain depth before any subject writes its own
            // depth: limbs and overlapping primitives cannot outline themselves.
            let mut silhouette = pass.clone();
            silhouette.stage = RenderStage::Occluded3d;
            silhouette.occluded_color = Some(color);
            frame.push(silhouette);
            pass.stage = RenderStage::Visible3d;
        }
        frame.push(pass);
        Ok(())
    }
}

/// One model to draw, and what about it is not the model's own.
pub(super) struct DrawnModel<'a> {
    pub entity: EntityId,
    /// What a problem with it is reported against.
    pub named: &'static str,
    pub asset: &'a Arc<RenderModel>,
    /// How it stands, for a model with a rig.
    pub pose: Option<ModelPose>,
    pub layer: i32,
    pub occluded_color: Option<[f32; 4]>,
    /// Emission in place of the material's.
    pub glow: Option<[f32; 3]>,
}

impl SceneExtractor {
    /// How an entity's model stands: where its clip has got to, or as that
    /// clip begins when nothing is playing it, as in an editor. `None` for a
    /// model at rest.
    pub(crate) fn model_pose(
        &self,
        world: &World,
        entity: sindri_core::EntityId,
        asset: &RenderModel,
        animations: Option<&crate::ModelAnimations>,
    ) -> Result<Option<ModelPose>, SceneExtractError> {
        let Some(rig) = asset.rig() else {
            return Ok(None);
        };
        if let Some(pose) = animations.and_then(|animations| animations.pose(entity, rig)) {
            return Ok(Some(pose));
        }
        let animation = self
            .components
            .get::<crate::ModelAnimationComponent>(world, entity)?;
        Ok(animation
            .and_then(|animation| animation.playing)
            .and_then(|name| rig.clip(&name))
            .map(|clip| rig.sample(clip, 0.0)))
    }

    /// What this frame's cubes and models are culled against, or `None` to
    /// draw them all: with no world camera, or an environment or light the
    /// frame cannot read, nothing is dropped and the draws report the error.
    pub(super) fn culling(
        &self,
        world: &World,
        cameras: &ResolvedCameras,
    ) -> Option<super::frustum::Culling> {
        let camera = cameras.world?.view_projection;
        let settings = self.world_settings(world).ok()?;
        let shadow = settings.shadows.enabled.then(|| {
            sindri_render::light_view_projection(camera, &settings.lighting, settings.shadows)
        });
        let local = settings
            .shadows
            .enabled
            .then(|| {
                sindri_render::spotlight_view_projection(&settings.lighting).map(|(_, view)| view)
            })
            .flatten()
            // One that lights nothing on screen keeps nothing for its shadow.
            .filter(|light| sindri_render::light_reaches_view(*light, camera));
        Some(super::frustum::Culling::new(camera, shadow).with_local_shadow(local))
    }
}
