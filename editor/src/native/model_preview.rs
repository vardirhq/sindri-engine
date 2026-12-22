//! Playing the selected model's clip in the Scene view without Play.
//!
//! Only the selected ones, as with particles: a crowd would otherwise walk on
//! the spot the whole time anyone edited it. The rest stand as their clips
//! begin.

use std::time::{Duration, Instant};

use sindri_core::{EntityId, SceneComponent, World};
use sindri_scene::{ModelAnimationComponent, ModelAnimations, ModelComponent, SceneExtractor};

use crate::selection::Selection;

/// The longest step a preview takes, so a pause in redrawing does not skip a
/// clip ahead.
const LONGEST_STEP: Duration = Duration::from_millis(100);

#[derive(Default)]
pub(super) struct ModelPreview {
    last: Option<Instant>,
    animations: ModelAnimations,
}

impl ModelPreview {
    pub(super) const fn animations(&self) -> &ModelAnimations {
        &self.animations
    }

    /// Steps the selected models. True while there is anything to watch.
    pub(super) fn step(
        &mut self,
        world: &World,
        scene: &SceneExtractor,
        selection: &Selection,
    ) -> bool {
        let now = Instant::now();
        let step = self
            .last
            .map_or(Duration::ZERO, |last| (now - last).min(LONGEST_STEP));
        let watching = self.advance(world, scene, selection.all(), step);
        self.last = watching.then_some(now);
        watching
    }

    fn advance(
        &mut self,
        world: &World,
        scene: &SceneExtractor,
        selected: &[EntityId],
        step: Duration,
    ) -> bool {
        let mut watching = false;
        for &entity in selected {
            let Some(data) = world.get(entity) else {
                continue;
            };
            if !data
                .components
                .contains_key(ModelAnimationComponent::TYPE_NAME)
            {
                continue;
            }
            watching = true;
            // Bound again each time, since a model can be loaded again.
            if let Ok(Some(model)) = scene.components().get::<ModelComponent>(world, entity)
                && let Some(rig) = scene.model(&model.asset).and_then(|model| model.rig())
            {
                self.animations.bind(model.asset, rig.clip_lengths());
            }
        }
        // A clip that cannot play is the inspector's to say.
        let _ = self.animations.advance_where(
            world,
            scene.components(),
            step.as_secs_f32(),
            |entity| selected.contains(&entity),
        );
        // One that plays once would otherwise be over before anyone looked.
        for &entity in selected {
            if self.animations.is_finished(entity) {
                self.animations.restart(entity);
            }
        }
        watching
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use serde_json::json;
    use sindri_core::{AssetId, EntityData};

    use super::*;

    #[test]
    fn only_a_selected_model_plays_and_one_that_ends_begins_again() {
        let bytes =
            include_bytes!("../../../crates/sindri-assets/tests/fixtures/models/rigged-arm.glb");
        let id = AssetId::new("models/arm.glb").unwrap();
        let arm = sindri_assets::AssetDecoder::decode(
            &sindri_assets::ModelAssetDecoder,
            sindri_assets::AssetBytes::new(id.clone(), bytes.to_vec()),
        )
        .unwrap();
        let mut scene = SceneExtractor::new().unwrap();
        scene.bind_model(
            id,
            Arc::clone(&sindri::model::prepare(arm).unwrap().resource),
        );
        let mut world = World::default();
        let mut spawn = || {
            world.spawn(EntityData {
                components: [
                    (
                        "sindri.model".to_owned(),
                        json!({ "asset": "models/arm.glb" }),
                    ),
                    (
                        "sindri.animation.model".to_owned(),
                        json!({ "playing": "snap", "once": ["snap"] }),
                    ),
                ]
                .into(),
                ..EntityData::default()
            })
        };
        let (one, other) = (spawn(), spawn());
        let mut preview = ModelPreview::default();
        let step = Duration::from_millis(300);
        assert!(!preview.advance(&world, &scene, &[], step));
        assert!(preview.advance(&world, &scene, &[one], step));
        let time = |preview: &ModelPreview, entity| preview.animations().time(entity);
        assert!(time(&preview, one).unwrap() > 0.2);
        assert_eq!(time(&preview, other), None);
        // Half a second long, so this step ends it.
        preview.advance(&world, &scene, &[one], step);
        assert_eq!(time(&preview, one), Some(0.0));
        preview.advance(&world, &scene, &[other], step);
        assert_eq!(time(&preview, one), None, "deselected, it stands again");
    }
}
