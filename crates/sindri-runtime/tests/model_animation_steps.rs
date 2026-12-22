//! A script drives a real rigged model's clips through the shared step, with
//! nothing drawing it.

use serde_json::json;
use sindri_assets::{AssetBytes, AssetDecoder, ModelAsset, ModelAssetDecoder};
use sindri_core::{AssetId, EntityData, EntityId, Transform3D, World};
use sindri_decay::ScriptSources;
use sindri_platform::InputState;
use sindri_runtime::{
    Session,
    model_assets::{ModelCollisionUse, collision_world_references},
};
use sindri_scene::SceneExtractor;

/// Clips: `bend`, two seconds, and `snap`, half a second.
fn arm() -> ModelAsset {
    ModelAssetDecoder
        .decode(AssetBytes::new(
            id(),
            include_bytes!("../../sindri-assets/tests/fixtures/models/rigged-arm.glb").to_vec(),
        ))
        .unwrap()
}

fn id() -> AssetId {
    AssetId::new("models/arm.glb").unwrap()
}

fn stage(script: &str) -> (Session, World, EntityId) {
    let mut world = World::default();
    let arm_entity = world.spawn(EntityData {
        transform_3d: Some(Transform3D::default()),
        components: [
            (
                "sindri.script".to_owned(),
                json!({ "source": "arm.decay", "script": "Arm" }),
            ),
            ("sindri.model".to_owned(), json!({ "asset": id() })),
            (
                "sindri.animation.model".to_owned(),
                json!({ "playing": "bend", "once": ["snap"], "fade": 0.1 }),
            ),
        ]
        .into_iter()
        .collect(),
        ..EntityData::default()
    });
    let mut components = SceneExtractor::new().unwrap().components().clone();
    components
        .register::<sindri_decay::ScriptComponent>("Script")
        .unwrap();
    // As a host does: ask the scene what gameplay needs, then bind it.
    let wanted = collision_world_references(&world, &components).unwrap();
    assert_eq!(
        wanted[&id()],
        ModelCollisionUse {
            clips: true,
            ..ModelCollisionUse::default()
        }
    );
    let mut sources = ScriptSources::new();
    sources.insert("arm.decay", script);
    let mut session = Session::with_sources(components, sources);
    session
        .bind_model_collisions(id(), &arm(), wanted[&id()])
        .unwrap();
    (session, world, arm_entity)
}

fn step(session: &mut Session, world: &mut World) -> Vec<String> {
    let report = session
        .step(world, &InputState::default(), (640.0, 360.0), 0.125)
        .unwrap();
    let failures = report.scripts.failures.iter().map(ToString::to_string);
    failures.chain(report.problems).collect()
}

fn playing(world: &World, entity: EntityId) -> String {
    world.get(entity).unwrap().components["sindri.animation.model"]["playing"]
        .as_str()
        .unwrap_or_default()
        .to_owned()
}

#[test]
fn a_script_waits_for_one_clip_to_end_and_plays_another() {
    let (mut session, mut world, arm) = stage(
        r#"
        script Arm {
            fn start() {
                Animation.fade_to(this.entity, "snap", 0.25);
            }
            fn update(dt: number) {
                if Animation.clip(this.entity) == "snap" && Animation.is_finished(this.entity) {
                    Animation.play(this.entity, "bend");
                    Animation.set_speed(this.entity, 2.0);
                }
            }
        }
        "#,
    );
    for _ in 0..4 {
        assert_eq!(step(&mut session, &mut world), Vec::<String>::new());
        assert_eq!(playing(&world, arm), "snap");
    }
    assert!(session.model_animations().is_finished(arm));
    assert_eq!(step(&mut session, &mut world), Vec::<String>::new());
    assert_eq!(playing(&world, arm), "bend");
    let time = session.model_animations().time(arm).unwrap();
    assert!((time - 0.25).abs() < 1e-5, "twice as fast: {time}");
    // Two seconds long, so it comes round after eight steps at that speed.
    for _ in 0..8 {
        step(&mut session, &mut world);
    }
    let time = session.model_animations().time(arm).unwrap();
    assert!((time - 0.25).abs() < 1e-5, "it repeats: {time}");
}

#[test]
fn a_clip_the_model_does_not_have_is_reported() {
    let (mut session, mut world, _) =
        stage(r#"script Arm { fn start() { Animation.play(this.entity, "wave"); } }"#);
    let problems = step(&mut session, &mut world);
    assert_eq!(
        problems,
        ["Model Animation: the model has no clip named \"wave\"; it has bend, snap"]
    );
}

#[test]
fn a_restored_run_goes_on_from_where_its_clip_was() {
    let (mut session, mut world, arm) = stage("script Arm { }");
    step(&mut session, &mut world);
    let (then, before) = (world.clone(), session.checkpoint());
    step(&mut session, &mut world);
    let time = session.model_animations().time(arm);
    session.restore(&before);
    world = then;
    assert_eq!(step(&mut session, &mut world), Vec::<String>::new());
    assert_eq!(session.model_animations().time(arm), time);
}
