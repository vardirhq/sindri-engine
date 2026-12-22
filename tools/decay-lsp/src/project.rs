use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
};

use serde_json::Value;

#[derive(Default)]
pub(crate) struct ProjectIndex {
    pub(crate) entity_names: BTreeSet<String>,
    pub(crate) audio_assets: BTreeSet<String>,
    /// Every scene, by the name `Scene.go` takes.
    pub(crate) scenes: BTreeSet<String>,
    pub(crate) tags: BTreeSet<String>,
    pub(crate) actions: BTreeSet<String>,
}

impl ProjectIndex {
    pub(crate) fn scan(root: Option<&Path>) -> Self {
        let mut index = Self::default();
        if let Some(root) = root {
            index.scan_dir(root, root);
        }
        index
    }

    /// `asset_root` is the folder references in this directory resolve from.
    fn scan_dir(&mut self, asset_root: &Path, directory: &Path) {
        let project = directory.join("sindri.toml").is_file();
        let own = project.then(|| project_asset_root(directory));
        let asset_root = own.as_deref().unwrap_or(asset_root);
        let Ok(entries) = fs::read_dir(directory) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                if !matches!(
                    path.file_name().and_then(|name| name.to_str()),
                    Some(".git" | "target" | "node_modules")
                ) {
                    self.scan_dir(asset_root, &path);
                }
                continue;
            }

            let relative = path
                .strip_prefix(asset_root)
                .unwrap_or(&path)
                .to_string_lossy()
                .replace('\\', "/");
            let extension = path
                .extension()
                .and_then(|extension| extension.to_str())
                .map(str::to_ascii_lowercase);
            if matches!(extension.as_deref(), Some("wav" | "ogg" | "mp3" | "flac")) {
                self.audio_assets.insert(relative.clone());
            }
            // A prefab's entities are named in the prefab, and every instance
            // of it is an entity by that name in the running world.
            if !matches!(extension.as_deref(), Some("scene" | "prefab")) {
                continue;
            }
            if extension.as_deref() == Some("scene") {
                self.scenes.insert(relative);
            }
            let Ok(text) = fs::read_to_string(&path) else {
                continue;
            };
            let Ok(value) = serde_json::from_str::<Value>(&text) else {
                continue;
            };
            collect_entity_names(&value, &mut self.entity_names);
            self.collect_components(&value);
        }
    }

    /// The tags and input actions its entities' components declare.
    fn collect_components(&mut self, scene: &Value) {
        for entity in scene
            .get("entities")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            let component =
                |name: &str, field: &str| entity.get("components")?.get(name)?.get(field);
            self.tags
                .extend(texts(component("sindri.tags", "tags"), "name"));
            self.actions
                .extend(texts(component("sindri.input.actions", "actions"), "name"));
        }
    }
}

/// The text in each entry of a list, or in each entry's `field`.
fn texts<'a>(list: Option<&'a Value>, field: &'a str) -> impl Iterator<Item = String> + 'a {
    list.and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(move |entry| entry.as_str().or_else(|| entry.get(field)?.as_str()))
        .map(str::to_owned)
}

/// Where a project's assets live, by the rule the runtime and export use:
/// `assets/` when it has one, else beside its `sindri.toml`.
fn project_asset_root(project: &Path) -> PathBuf {
    let assets = project.join("assets");
    if assets.is_dir() {
        assets
    } else {
        project.to_path_buf()
    }
}

fn collect_entity_names(scene: &Value, into: &mut BTreeSet<String>) {
    let Some(entities) = scene.get("entities").and_then(Value::as_array) else {
        return;
    };
    for entity in entities {
        if let Some(name) = entity.get("name").and_then(Value::as_str) {
            into.insert(name.to_owned());
        }
        // An instance renamed in the scene is found by its new name.
        let renamed = entity
            .pointer("/prefab/overrides")
            .and_then(Value::as_object)
            .into_iter()
            .flat_map(|overrides| overrides.values())
            .filter_map(|changes| changes.get("name").and_then(Value::as_str));
        into.extend(renamed.map(str::to_owned));
    }
}

#[cfg(test)]
mod tests {
    use super::ProjectIndex;

    /// The same project gives the same answers in the same order, whatever
    /// order the file system lists it in: everything is kept sorted.
    #[test]
    fn the_index_is_the_same_whatever_order_files_are_listed_in() {
        let root = std::env::temp_dir().join(format!("decay-lsp-index-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("assets/audio")).unwrap();
        std::fs::write(root.join("sindri.toml"), "").unwrap();
        for name in ["zebra", "apple", "mango"] {
            std::fs::write(root.join(format!("assets/audio/{name}.wav")), b"").unwrap();
            std::fs::write(
                root.join(format!("assets/{name}.scene")),
                format!(r#"{{"entities":[{{"name":"{name}-thing"}}]}}"#),
            )
            .unwrap();
        }
        let first = ProjectIndex::scan(Some(&root));
        let again = ProjectIndex::scan(Some(&root));
        std::fs::remove_dir_all(&root).unwrap();
        let names: Vec<_> = first.entity_names.iter().cloned().collect();
        assert_eq!(names, ["apple-thing", "mango-thing", "zebra-thing"]);
        let audio: Vec<_> = first.audio_assets.iter().cloned().collect();
        assert_eq!(
            audio,
            ["audio/apple.wav", "audio/mango.wav", "audio/zebra.wav"]
        );
        assert_eq!(first.entity_names, again.entity_names);
        assert_eq!(first.audio_assets, again.audio_assets);
    }
}
