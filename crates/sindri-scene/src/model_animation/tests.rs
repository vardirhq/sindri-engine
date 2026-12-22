use glam::{Mat4, Quat, Vec3};
use serde_json::json;
use sindri_core::{AssetId, ComponentSchemaRegistry, EntityData, EntityId, World};
use sindri_render::{
    ClipChannel, ClipKeys, ModelClip, ModelData, ModelHierarchyNode, ModelRig, ModelRigParts,
    NodePlacement,
};

use super::ModelAnimations;

/// Moves its one node to `x`: 1 for `walk`, 2 for `run` and 4 for `jump`.
fn rig() -> ModelRig {
    let node = NodePlacement {
        translation: Vec3::ZERO,
        rotation: Quat::IDENTITY,
        scale: Vec3::ONE,
    };
    let clip = |name: &str, x: f32| ModelClip {
        name: Some(name.to_owned()),
        duration: 1.0,
        channels: vec![ClipChannel {
            node: 0,
            times: vec![0.0],
            keys: ClipKeys::Translation(vec![Vec3::X * x]),
            step: false,
        }],
    };
    let data = ModelData {
        nodes: vec![ModelHierarchyNode {
            name: None,
            local_transform: Mat4::IDENTITY,
            children: vec![],
            mesh: None,
        }],
        roots: vec![0],
        ..ModelData::default()
    };
    let parts = ModelRigParts {
        rest: vec![Some(node)],
        node_skins: vec![None],
        clips: vec![clip("walk", 1.0), clip("run", 2.0), clip("jump", 4.0)],
        ..ModelRigParts::default()
    };
    ModelRig::new(&data, parts).unwrap()
}

struct Stage {
    world: World,
    registry: ComponentSchemaRegistry,
    animations: ModelAnimations,
    hero: EntityId,
}

impl Stage {
    fn new(animation: &serde_json::Value) -> Self {
        let mut world = World::default();
        let hero = world.spawn(EntityData {
            components: [
                (
                    "sindri.model".to_owned(),
                    json!({ "asset": "models/hero.glb" }),
                ),
                ("sindri.animation.model".to_owned(), animation.clone()),
            ]
            .into_iter()
            .collect(),
            ..EntityData::default()
        });
        let mut animations = ModelAnimations::default();
        animations.bind(
            AssetId::new("models/hero.glb").unwrap(),
            [("walk", 1.0), ("run", 0.5), ("jump", 0.4)]
                .map(|(name, length)| (name.to_owned(), length))
                .into(),
        );
        Self {
            world,
            registry: crate::SceneExtractor::new().unwrap().components().clone(),
            animations,
            hero,
        }
    }

    fn set(&mut self, field: &str, value: serde_json::Value) {
        let entity = self.world.get_mut(self.hero).unwrap();
        entity.components.get_mut("sindri.animation.model").unwrap()[field] = value;
    }

    fn advance(&mut self, seconds: f32) -> Vec<String> {
        self.animations
            .advance(&self.world, &self.registry, seconds)
            .unwrap()
    }

    fn x(&self) -> f32 {
        let pose = self.animations.pose(self.hero, &rig()).unwrap();
        pose.node(0).unwrap().translation.x
    }

    fn time(&self) -> f32 {
        self.animations.time(self.hero).unwrap()
    }
}

fn near(found: f32, expected: f32) {
    assert!((found - expected).abs() < 1e-4, "{found} is not {expected}");
}

#[test]
fn a_clip_repeats_unless_it_plays_once() {
    let mut stage = Stage::new(&json!({ "playing": "walk", "once": ["jump"], "fade": 0.0 }));
    stage.advance(0.75);
    near(stage.x(), 1.0);
    stage.advance(0.75);
    near(stage.time(), 0.5);
    assert!(!stage.animations.is_finished(stage.hero));

    stage.set("playing", json!("jump"));
    stage.advance(0.3);
    near(stage.time(), 0.3);
    assert!(!stage.animations.is_finished(stage.hero));
    stage.advance(0.3);
    near(stage.time(), 0.4);
    assert!(stage.animations.is_finished(stage.hero));
    stage.animations.restart(stage.hero);
    assert!(!stage.animations.is_finished(stage.hero));
    near(stage.time(), 0.0);
}

#[test]
fn a_change_of_clip_fades_even_when_it_is_changed_again() {
    let mut stage = Stage::new(&json!({ "playing": "walk", "fade": 0.4 }));
    stage.advance(0.1);
    near(stage.x(), 1.0);
    stage.set("playing", json!("run"));
    stage.advance(0.1);
    near(stage.x(), 1.25);
    stage.advance(0.1);
    near(stage.x(), 1.5);
    // Changing its mind carries on from where it was, without a jump.
    stage.set("playing", json!("jump"));
    stage.advance(0.001);
    assert!((stage.x() - 1.5).abs() < 0.02, "{}", stage.x());
    stage.advance(0.5);
    near(stage.x(), 4.0);
    // And from a clip back to rest.
    stage.set("playing", json!(null));
    stage.advance(0.2);
    near(stage.x(), 2.0);
    assert_eq!(stage.animations.time(stage.hero), None);
}

#[test]
fn a_script_can_choose_the_fade_for_one_change() {
    let mut stage = Stage::new(&json!({ "playing": "walk", "fade": 0.4 }));
    stage.advance(0.1);
    stage.animations.fade_next(stage.hero, 0.0);
    stage.set("playing", json!("run"));
    stage.advance(0.1);
    near(stage.x(), 2.0);
    stage.set("playing", json!("walk"));
    stage.advance(0.1);
    near(stage.x(), 1.75);
}

#[test]
fn speed_scales_the_clip_and_not_the_fade() {
    let mut stage = Stage::new(&json!({ "playing": "walk", "speed": 0.5, "fade": 0.2 }));
    stage.advance(0.5);
    near(stage.time(), 0.25);
    stage.set("speed", json!(0.0));
    stage.set("playing", json!("run"));
    stage.advance(0.2);
    near(stage.time(), 0.0);
    near(stage.x(), 2.0);
}

#[test]
fn a_clip_the_model_lacks_is_named_and_leaves_it_at_rest() {
    let mut stage = Stage::new(&json!({ "playing": "wlak" }));
    let problems = stage.advance(0.1);
    assert_eq!(
        problems,
        ["the model has no clip named \"wlak\"; it has jump, run, walk"]
    );
    near(stage.x(), 0.0);
    stage.set("playing", json!("walk"));
    stage.set("speed", json!(-1.0));
    assert!(stage.advance(0.1)[0].contains("zero or more"));
}

#[test]
fn flicking_between_clips_does_not_pile_them_up() {
    let mut stage = Stage::new(&json!({ "playing": "walk", "fade": 100.0 }));
    for turn in 0..50 {
        stage.set("playing", json!(if turn % 2 == 0 { "run" } else { "walk" }));
        stage.advance(0.01);
    }
    assert_eq!(
        stage.animations.layers[&stage.hero].len(),
        super::MAX_LAYERS
    );
    stage.world.despawn_recursive(stage.hero).unwrap();
    stage.advance(0.01);
    assert!(stage.animations.layers.is_empty());
}
