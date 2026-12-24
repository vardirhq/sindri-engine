//! A model stands as its clip has it, playing or not, and is culled there.

use std::sync::Arc;

use glam::{Mat4, Quat, Vec3};
use serde_json::json;
use sindri_core::{AssetId, EntityData, EntityId, Transform3D, World};
use sindri_render::{
    ClipChannel, ClipKeys, FrameCommand, ModelClip, ModelData, ModelGeometry, ModelHierarchyNode,
    ModelIndexData, ModelRigParts, ModelVertex, NodePlacement, RenderModel, Viewport,
};
use sindri_scene::{CameraView, ModelAnimations, SceneExtractor, SceneRuntime, TextureBindings};

/// A triangle its clip carries 50 to the right over one second.
fn slider() -> Arc<RenderModel> {
    let vertex = |x, y| ModelVertex {
        position: [x, y, 0.0],
        normal: [0.0, 0.0, 1.0],
        uv: [0.0, 0.0],
        color: ModelVertex::PLAIN,
    };
    let data = ModelData {
        nodes: vec![ModelHierarchyNode {
            name: None,
            local_transform: Mat4::IDENTITY,
            children: vec![],
            mesh: Some(0),
        }],
        roots: vec![0],
        meshes: vec![vec![ModelGeometry {
            vertices: vec![vertex(0.0, 0.0), vertex(1.0, 0.0), vertex(0.0, 1.0)],
            indices: ModelIndexData::U16(vec![0, 1, 2]),
            material: None,
        }]],
        ..ModelData::default()
    };
    let parts = ModelRigParts {
        rest: vec![Some(NodePlacement {
            translation: Vec3::ZERO,
            rotation: Quat::IDENTITY,
            scale: Vec3::ONE,
        })],
        node_skins: vec![None],
        influences: vec![vec![vec![]]],
        skins: vec![],
        clips: vec![ModelClip {
            name: Some("slide".to_owned()),
            duration: 1.0,
            channels: vec![ClipChannel {
                node: 0,
                times: vec![0.0, 1.0],
                keys: ClipKeys::Translation(vec![Vec3::X, Vec3::X * 51.0]),
                step: false,
            }],
        }],
    };
    Arc::new(RenderModel::rigged(data, parts).unwrap())
}

#[derive(Debug, PartialEq)]
enum Drawn {
    Not,
    AtRest,
    At(f32),
}

struct Stage {
    world: World,
    extractor: SceneExtractor,
    slider: EntityId,
}

fn stage(playing: &serde_json::Value) -> Stage {
    let mut world = World::default();
    let mut spawn = |z: f32, components: serde_json::Value| {
        let serde_json::Value::Object(components) = components else {
            unreachable!()
        };
        world.spawn(EntityData {
            transform_3d: Some(Transform3D {
                position: [0.0, 0.0, z],
                ..Transform3D::default()
            }),
            components: components.into_iter().collect(),
            ..EntityData::default()
        })
    };
    spawn(
        10.0,
        json!({ "sindri.camera": {
            "projection": "orthographic", "vertical_size": 10, "near": 0.1, "far": 100
        } }),
    );
    let slider_entity = spawn(
        0.0,
        json!({
            "sindri.model": { "asset": "models/slider.glb" },
            "sindri.animation.model": { "playing": playing }
        }),
    );
    let mut extractor = SceneExtractor::new().unwrap();
    extractor.bind_model(AssetId::new("models/slider.glb").unwrap(), slider());
    Stage {
        world,
        extractor,
        slider: slider_entity,
    }
}

impl Stage {
    /// Where the model's node stands in what is drawn, if it is drawn.
    fn drawn(&self, animations: Option<&ModelAnimations>) -> Drawn {
        let runtime = SceneRuntime {
            model_animations: animations,
            ..SceneRuntime::default()
        };
        let frame = self
            .extractor
            .extract_animated(
                &self.world,
                Viewport::new(100, 100),
                CameraView::default(),
                &TextureBindings::new(),
                runtime,
            )
            .unwrap();
        frame
            .passes()
            .iter()
            .find_map(|pass| match &pass.command {
                FrameCommand::Model { pose, .. } => {
                    let pose = pose.as_ref().map(|pose| pose.node(0).unwrap());
                    Some(pose.map_or(Drawn::AtRest, |node| Drawn::At(node.translation.x)))
                }
                _ => None,
            })
            .unwrap_or(Drawn::Not)
    }
}

#[test]
fn a_model_nothing_plays_stands_as_its_clip_begins() {
    assert_eq!(stage(&json!("slide")).drawn(None), Drawn::At(1.0));
    assert_eq!(stage(&json!(null)).drawn(None), Drawn::AtRest);
}

#[test]
fn a_playing_model_is_drawn_and_culled_where_its_clip_has_it() {
    let stage = stage(&json!("slide"));
    let mut animations = ModelAnimations::default();
    animations.bind(
        AssetId::new("models/slider.glb").unwrap(),
        [("slide".to_owned(), 1.0)].into(),
    );
    let mut advance = |seconds| {
        animations
            .advance(&stage.world, stage.extractor.components(), seconds)
            .unwrap();
        stage.drawn(Some(&animations))
    };
    let shown = advance(0.05);
    assert!(
        matches!(shown, Drawn::At(x) if (x - 3.5).abs() < 1e-4),
        "{shown:?}"
    );
    // The view is five wide either side, and the clip has carried it out.
    assert_eq!(advance(0.45), Drawn::Not);
    assert!(stage.world.contains(stage.slider));
}
