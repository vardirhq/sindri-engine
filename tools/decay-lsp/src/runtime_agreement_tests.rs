//! Preflight and the runtime compile the same script to the same answer.
//!
//! A script that passes `--check` and then fails to load sends its author
//! looking in the wrong place, so each snippet here goes through both: the
//! environment `--check` builds from files, and the program a game loads.

use std::fs;

use serde_json::json;
use sindri_core::{ComponentSchemaRegistry, EntityData, SceneComponent, World};
use sindri_decay::{ScriptComponent, ScriptSources, Scripts};

const GUARD: &str = "let hit = Physics3d.raycast(\
    Vec3(0.0, 0.0, 0.0), Vec3(0.0, -1.0, 0.0), 5.0, 1.0, false, null);";

/// What `--check` says of a file in a project of its own, beside `helpers.decay`.
fn preflight(name: &str, helpers: &str, source: &str) -> Vec<String> {
    let root = std::env::temp_dir().join(format!("decay-agree-{}-{name}", std::process::id()));
    fs::create_dir_all(&root).unwrap();
    fs::write(root.join("sindri.toml"), "").unwrap();
    fs::write(root.join("helpers.decay"), helpers).unwrap();
    fs::write(root.join("probe.decay"), source).unwrap();
    let environment = crate::check::environment_for(Some(&root));
    fs::remove_dir_all(&root).unwrap();
    decay_semantic::analyze_with_environment(source, &environment)
        .diagnostics
        .into_iter()
        .map(|diagnostic| diagnostic.message)
        .collect()
}

/// What a game says when it loads a scene with the script on an entity.
fn runtime(helpers: &str, source: &str) -> Vec<String> {
    let mut components = ComponentSchemaRegistry::default();
    components.register::<ScriptComponent>("Script").unwrap();
    let mut world = World::default();
    world.spawn(EntityData {
        components: [(
            ScriptComponent::TYPE_NAME.to_owned(),
            json!({ "source": "probe.decay", "script": "Probe" }),
        )]
        .into_iter()
        .collect(),
        ..EntityData::default()
    });
    let mut sources = ScriptSources::new();
    sources.insert("scripts/helpers.decay", helpers);
    sources.insert("probe.decay", source);
    Scripts::new()
        .compile(&world, &components, &sources)
        .iter()
        .map(ToString::to_string)
        .collect()
}

#[test]
fn null_checks_narrow_the_same_in_preflight_and_at_load() {
    for (name, condition, accepted) in [
        ("or", "hit == null || hit.entity == this.entity", true),
        ("and", "hit != null && hit.distance < 1.0", true),
        ("wrong-or", "hit != null || hit.distance < 1.0", false),
        ("wrong-and", "hit == null && hit.distance < 1.0", false),
        ("unchecked", "hit.distance < 1.0", false),
    ] {
        let source = format!(
            "script Probe {{ fn update(dt: number) {{ {GUARD} if {condition} {{ return; }} }} }}"
        );
        let (checked, loaded) = (preflight(name, "", &source), runtime("", &source));
        assert_eq!(checked.is_empty(), accepted, "{condition}: {checked:?}");
        assert_eq!(loaded.is_empty(), accepted, "{condition}: {loaded:?}");
        for message in checked {
            assert!(
                loaded.iter().any(|failure| failure.contains(&message)),
                "{condition}: preflight said {message:?}, loading said {loaded:?}"
            );
        }
    }
}

/// A host may name a file by its whole path, so the message names the file
/// alone and reads the same in both.
#[test]
fn another_files_own_name_is_found_the_same_in_preflight_and_at_load() {
    let helpers = "const FAR: f32 = 8.0; fn twice(x: f32) -> f32 { return x * 2.0; }";
    let source = "script Probe { fn update(dt: number) { let far = twice(FAR); } }";
    let (checked, loaded) = (
        preflight("private", helpers, source),
        runtime(helpers, source),
    );
    assert_eq!(checked.len(), 2, "{checked:?}");
    for message in checked {
        assert!(
            message.contains("`helpers.decay` declares it for itself alone"),
            "{message}"
        );
        assert!(
            loaded.iter().any(|failure| failure.contains(&message)),
            "preflight said {message:?}, loading said {loaded:?}"
        );
    }
}
