//! Drawing the fleck pool, which is not a scan of the world.
//!
//! Every fleck goes through the same batching as a world sprite, so a burst
//! merges with whatever else is on its layer rather than costing a draw call of
//! its own. What it skips is the part the measurement blamed: there is no
//! per-fleck component to look up, no payload to deserialize, and no entity to
//! find — the pool is already the array this needs.

use glam::{Mat4, Vec3};
use sindri_core::SpriteRef;
use sindri_render::{SpriteInstance, TextureRegistry, TransparentOrder, UvRect};

use crate::{Effects2d, FleckLie, FleckLight};

use super::camera::ResolvedCameras;
use super::camera::view::camera_distance;
use super::sprite::{DrawSpace, SpriteBatches, SpriteDraw};
use super::{SceneExtractError, SceneExtractor};
use crate::TextureBindings;

impl SceneExtractor {
    pub(super) fn push_effects(
        effects: Option<&Effects2d>,
        cameras: &ResolvedCameras,
        textures: &TextureBindings,
        batches: &mut SpriteBatches,
    ) -> Result<(), SceneExtractError> {
        let Some(effects) = effects.filter(|pool| pool.live() > 0) else {
            return Ok(());
        };
        let camera = cameras.world.ok_or(SceneExtractError::MissingWorldCamera)?;
        // Looked up once a picture rather than once a fleck.
        let pictures: Vec<_> = effects
            .textures()
            .iter()
            .map(|name| {
                SpriteRef::parse(name).map_or((TextureRegistry::MISSING, UvRect::FULL), |sprite| {
                    textures.resolve_sprite(&sprite)
                })
            })
            .collect();
        for (index, fleck) in effects.flecks().iter().enumerate() {
            let Some((texture, rect)) = pictures.get(effects.texture_of(fleck)).copied() else {
                continue;
            };
            let position = Vec3::new(fleck.position[0], fleck.position[1], 0.0);
            let FleckLie {
                center,
                size,
                rotation,
            } = effects.lie_of(fleck);
            let model = Mat4::from_translation(Vec3::new(center[0], center[1], 0.0))
                * Mat4::from_rotation_z(rotation)
                * Mat4::from_scale(Vec3::new(size[0], size[1], 1.0));
            // Flecks share a layer and are drawn back to front by distance like
            // any other transparent thing. The index breaks ties, which keeps a
            // frame deterministic without anyone sorting the pool itself — the
            // pool's order is a swap-remove artefact and means nothing.
            let order = TransparentOrder::new(
                fleck.layer,
                camera_distance(camera.view, position),
                u32::try_from(index).unwrap_or(u32::MAX),
            )?;
            let sprite = SpriteInstance::new(model, effects.color_of(fleck)).with_uv_rect(rect);
            batches.push(SpriteDraw {
                mask: None,
                shader: None,
                normal_map: None,
                clip: None,
                space: DrawSpace::World,
                texture,
                order,
                sprite: match fleck.light {
                    FleckLight::Lit => sprite.lit(true),
                    FleckLight::Glowing => sprite,
                    FleckLight::Added => sprite.added(),
                },
            });
        }
        Ok(())
    }
}
