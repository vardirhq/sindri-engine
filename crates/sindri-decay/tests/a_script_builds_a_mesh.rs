//! `Mesh.*`: geometry a script makes while the game runs.

use serde_json::json;
use sindri_core::{ComponentSchemaRegistry, EntityData, SceneComponent, World};
use sindri_decay::{ScriptComponent, ScriptFrame, ScriptReport, ScriptSources, Scripts};
use sindri_platform::InputState;
use sindri_scene::{BuiltMeshes, SceneExtractor};

fn registry() -> ComponentSchemaRegistry {
    let mut registry = SceneExtractor::new()
        .expect("the builtin components register")
        .components()
        .clone();
    registry
        .register::<ScriptComponent>("Script")
        .expect("sindri.script registers");
    registry
}

fn run(body: &str, meshes: Option<&mut BuiltMeshes>) -> ScriptReport {
    let mut world = World::default();
    world.spawn(EntityData {
        components: std::iter::once((
            ScriptComponent::TYPE_NAME.to_owned(),
            json!({ "source": "house.decay", "script": "House" }),
        ))
        .collect(),
        ..EntityData::default()
    });
    let mut sources = ScriptSources::new();
    sources.insert(
        "house.decay",
        format!("script House {{ fn start() {{ {body} }} }}"),
    );
    let input = InputState::default();
    let mut frame = ScriptFrame::new(&sources, &input, 1.0 / 60.0);
    if let Some(meshes) = meshes {
        frame = frame.with_meshes(meshes);
    }
    Scripts::new().advance(&mut world, &registry(), frame)
}

#[test]
fn every_shape_builds_and_the_triangles_are_counted() {
    let mut meshes = BuiltMeshes::default();
    let report = run(
        r##"
        let o = Vec3(0.0, 0.0, 0.0); let x = Vec3(1.0, 0.0, 0.0); let y = Vec3(0.0, 1.0, 0.0);
        Mesh.begin();
        Mesh.paint(Color("#dd6e55"), 0.0);
        Mesh.triangle(o, x, y);
        Mesh.quad(o, x, x + y, y);
        Mesh.shaded_quad(o, x, x + y, y, 0.7, 0.7, 1.0, 1.0);
        Mesh.paint(Color(0.2, 0.3, 0.4), 1.0);
        Mesh.box(o, x, y, o, Vec3(1.0, 2.0, 0.1));
        Mesh.lathe(o, [Vec2(0.5, 0.0), Vec2(0.0, 1.0)], 6.0);
        print("" + Mesh.finish(this.entity));
        if Mesh.glow(this.entity, Color(1.0, 0.6, 0.2), 2.0) { print("lit"); }
        "##,
        Some(&mut meshes),
    );
    assert!(report.failures.is_empty(), "{:?}", report.failures);
    let printed: Vec<_> = report
        .printed
        .iter()
        .map(|line| line.message.as_str())
        .collect();
    assert_eq!(printed, ["23", "lit"]);
    assert_eq!(meshes.len(), 1);
}

#[test]
fn a_shape_with_no_mesh_begun_says_so() {
    let mut meshes = BuiltMeshes::default();
    let body = "Mesh.triangle(Vec3(0.0, 0.0, 0.0), Vec3(1.0, 0.0, 0.0), Vec3(0.0, 1.0, 0.0));";
    let report = run(body, Some(&mut meshes));
    let failure = format!("{:?}", report.failures);
    assert!(failure.contains("no mesh has been begun"), "{failure}");
}

#[test]
fn a_host_that_draws_none_refuses_rather_than_building_unseen() {
    let failure = format!("{:?}", run("Mesh.begin();", None).failures);
    assert!(failure.contains("draws no built meshes"), "{failure}");
}
