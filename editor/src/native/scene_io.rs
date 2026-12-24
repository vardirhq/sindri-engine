//! Opening, saving, and reloading a scene, and what the shell shows about it.

use std::path::{Path, PathBuf};

use eframe::egui::{self};
use sindri_core::{AssetKind, FieldMeaning, SceneDocument, World};
use sindri_decay::ScriptComponent;
use sindri_scene::{SceneExtractor, SpriteAnimations};

use crate::{scene_file::SceneFile, scripts::SceneScripts, textures::SceneTextures};

use super::EditorApp;
use super::runtime::{PLAYING_TIP, initialized_lifecycle};
use super::unsaved::Discarding;

/// One rendered view of the world, and the egui texture it is drawn through.
/// Everything a frame is derived from: the world, the schemas that read it, and
/// the runtime state beside it.
///
/// Together rather than as five arguments, because they are one thing — the
/// state of the open scene — and each view draws all of it or none of it.
#[derive(Clone, Copy)]
pub(super) struct SceneSource<'a> {
    pub(super) scene: &'a SceneExtractor,
    pub(super) world: &'a World,
    pub(super) animations: &'a SpriteAnimations,
    /// Where each animated model has got to, during Play.
    pub(super) model_animations: Option<&'a sindri_scene::ModelAnimations>,
    pub(super) effects: &'a sindri_scene::Effects2d,
    /// What scripts drew to show what they are thinking, during Play.
    pub(super) lines: &'a [sindri_scene::WorldLine],
    /// The meshes a playing run's scripts have built; none while it is still.
    pub(super) meshes: Option<&'a sindri_scene::BuiltMeshes>,
    pub(super) textures: &'a SceneTextures,
    /// Whether the view is lit by the editor rather than by the scene: the
    /// Scene view with its lighting toggled off.
    pub(super) studio_lighting: bool,
}

/// Opens the scene a launch named.
///
/// No fallback. Standing a different scene in for the one someone just named on
/// the command line reads as though theirs opened, so a path that is missing or
/// unreadable is reported and the editor opens on nothing — a window that says
/// what went wrong beats one that never appears, and beats one quietly showing
/// somebody else's scene.
///
/// Which scene a launch with no argument means is not this function's question
/// any more. `project::launch` answers it, in the same order of deliberateness
/// this used to: the command line, then the project the editor was last left
/// in, then the welcome window.
pub(super) fn open_named_scene(path: &str) -> (SceneFile, Option<String>) {
    match SceneFile::open(path) {
        Ok(file) => (file, None),
        Err(error) => (
            SceneFile::detached(SceneDocument::default()),
            Some(error.to_string()),
        ),
    }
}

/// The component schemas the editor understands.
///
/// `sindri.script` is registered here rather than in `sindri-scene`, because
/// the engine's scene crate must not learn about a language —
/// `SceneExtractor::register` exists for exactly this, a component the host
/// brings of its own. It is one function rather than an inline registration so
/// that the editor and everything asserting about the editor's scenes agree by
/// construction instead of by both remembering the same list.
pub fn scene_extractor() -> SceneExtractor {
    let mut scene = SceneExtractor::new().expect("the built-in component schemas register");
    // An editor's scene is invalid for as long as it takes to finish typing a
    // value, and a frame failed for that froze the viewport on its last good
    // image. Invalid environments and voxel worlds are drawn around instead,
    // and reported against their entity.
    scene.tolerate_invalid_components();
    // Fields but no default: a script names a source and a container, and
    // neither is something the engine can invent. The editor completes both
    // from the project and from what the source declares, which is why Script
    // is addable at all.
    scene
        .register_with_fields::<ScriptComponent>(
            "Script",
            serde_json::json!({
                "source": "",
                "script": "",
                "properties": {},
                "enabled": true
            }),
        )
        .expect("sindri.script registers");
    // A script names a file in the project, which is the one thing about this
    // component a panel cannot work out from the shape of its payload.
    scene
        .describe::<ScriptComponent>([("source", FieldMeaning::Asset(AssetKind::Script))])
        .expect("a script's source names a script");
    scene
}

pub use sindri_authoring::{load_document, load_world};

impl EditorApp {
    /// Writes the world back to the file it came from.
    ///
    /// Refused while the scene is playing. `self.world` is the *running* world
    /// then, so this used to write wherever the scripts had pushed everything
    /// over the authored scene, mark the result saved, and then have Stop
    /// restore a world the file no longer held. The guard is here as well as on
    /// the controls because the keyboard reaches this directly.
    pub(super) fn save(&mut self) {
        if !self.authoring_enabled() {
            self.report(format!("Not saved. {PLAYING_TIP}"));
            return;
        }
        match self.file.save(&self.world, self.scene.components()) {
            Ok(()) => {
                self.saved_revision = self.history.revision();
                self.notice = None;
                self.console.info(format!("Saved {}", self.file.label()));
            }
            Err(error) => self.report(error.to_string()),
        }
    }

    /// The directory a file dialog should open in.
    ///
    /// Beside the open scene, or the open project when there is no scene: a
    /// project can be opened with nothing in it yet, and a Save As that started
    /// in the working directory would offer to put the first scene somewhere
    /// outside the project it belongs to.
    pub(super) fn scene_directory(&self) -> PathBuf {
        self.file
            .path()
            .and_then(Path::parent)
            .map(Path::to_path_buf)
            .or_else(|| self.open_project_root.clone())
            .unwrap_or_else(|| PathBuf::from("."))
    }

    /// Asks for a scene file and opens it.
    ///
    /// Until this existed, the only way to open a scene was the command-line
    /// argument, which meant the editor could edit exactly the scene it was
    /// started on.
    pub(super) fn open_scene(&mut self) {
        let Some(path) = rfd::FileDialog::new()
            .add_filter("Sindri scene", &["scene"])
            .set_directory(self.scene_directory())
            .pick_file()
        else {
            return;
        };
        self.open_path(&path);
    }

    /// Replaces the open scene with the one in `path`.
    ///
    /// A different scene is a different world, so every runtime handle in the
    /// old one is now meaningless: history is cleared rather than left pointing
    /// at entities that no longer exist, and so is the selection. The file is
    /// only adopted once its world loads, so a scene that fails to open leaves
    /// the editor on the one that was already working.
    pub(super) fn open_path(&mut self, path: &Path) {
        let opened = match SceneFile::open(path) {
            Ok(opened) => opened,
            Err(error) => {
                self.report(error.to_string());
                return;
            }
        };
        match load_world(&self.scene, &opened) {
            Ok(world) => {
                self.file = opened;
                // A scene carries its project with it: one opened from inside a
                // project opens that project, and one opened outside every
                // project leaves the editor with none.
                self.adopt_project_for(path);
                self.project = self.project_tree();
                self.world = world;
                self.history.clear();
                self.selection.clear();
                self.tilemap_tool.reset();
                self.tile_volume_tool.reset();
                self.animation_tool.reset();
                self.saved_revision = self.history.revision();
                self.lifecycle = initialized_lifecycle();
                // A run belongs to the world it was started against, and a
                // freshly loaded world reuses entity slots from the start.
                self.abandon_run();
                self.notice = None;
                self.announce_scene();
                self.reload_textures();
                self.reload_scripts();
                self.remember_open_scene();
            }
            Err(error) => self.report(error),
        }
    }

    /// Follows the open scene's file when something else writes it: an agent,
    /// a script, another editor.
    ///
    /// With no unsaved edits the scene is read again, as the editor already
    /// does for scripts, textures, prefabs and styles. With some, it asks
    /// rather than choosing, because either way loses someone's work. Not
    /// while the scene plays: the run is of the scene as it was, and Stop
    /// returns to it, so the look waits for Stop.
    pub(super) fn follow_scene_on_disk(&mut self) {
        const LOOK_EVERY: std::time::Duration = std::time::Duration::from_secs(1);
        if self.scene_looked_at.elapsed() < LOOK_EVERY
            || self.confirming.is_some()
            || !self.authoring_enabled()
        {
            return;
        }
        self.scene_looked_at = std::time::Instant::now();
        if self.file.on_disk() != sindri_authoring::OnDisk::Changed {
            return;
        }
        if self.unsaved() {
            self.confirming = Some(Discarding::ChangedOnDisk);
        } else {
            self.reload();
            self.console.info(format!(
                "Read {} again: it changed on disk",
                self.file.label()
            ));
        }
    }

    /// Re-reads the file, discarding unsaved edits along with their history.
    pub(super) fn reload(&mut self) {
        if let Err(error) = self.file.reload() {
            self.report(error.to_string());
            return;
        }
        self.refresh_project();
        self.reset_to_authored();
    }

    /// Re-reads the directory the browser is showing.
    ///
    /// The tree is cached, so a file added or removed outside the editor is
    /// invisible until something asks for it again. Opening or reloading a
    /// scene asks, and so does the browser's own refresh control — which is
    /// what used to be an inert filter icon.
    pub(super) fn refresh_project(&mut self) {
        self.project = self.project_tree();
        self.tilemap_tool.palette.invalidate();
        self.animation_tool.palette.invalidate();
    }

    /// Changes the selection, ending any in-progress merge run so the next
    /// edit starts its own undo step.
    /// What to show the user, preferring what they just did over what the
    /// renderer is doing, since an action's failure is the newer news.
    pub(super) fn problem(&self) -> Option<&str> {
        self.notice.as_deref().or(self.render_error.as_deref())
    }

    /// Records which scene to reopen on the next launch.
    ///
    /// A detached scene clears it rather than leaving the previous one: the
    /// editor should reopen where it was left, and it was left nowhere.
    pub(super) fn remember_open_scene(&mut self) {
        self.preferences.last_scene = self.file.path().map(|path| path.display().to_string());
    }

    /// Names the open scene in the window title.
    ///
    /// The title is where an operating system shows what a window is for — in a
    /// task switcher, a dock, a window list — and "Sindri Editor" answers that
    /// with the name of the program. The file goes first because that is the
    /// part a switcher has room for, and the unsaved marker goes with it,
    /// matching the status bar rather than inventing a second vocabulary.
    pub(super) fn update_title(&mut self, context: &egui::Context) {
        let title = format!(
            "{}{} - Sindri Editor",
            self.file.label(),
            if self.unsaved() { " (unsaved)" } else { "" }
        );
        if title == self.title {
            return;
        }
        context.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
        self.title = title;
    }

    /// Says what a scene turned out to be once it was loaded.
    pub(super) fn announce_scene(&mut self) {
        self.console.info(format!(
            "Opened {} - {} entities",
            self.file.label(),
            self.world.len()
        ));
        for (source, reason) in self.file.missing().to_vec() {
            self.console.warning(format!(
                "{reason}. Its instances are placeholders, and are saved back as \
                 they were; restore {source} and reopen the scene to see them"
            ));
        }
        self.frame_scene_camera();
    }

    /// Starts the open scene's textures loading from its own directory.
    ///
    /// A new scene resolves its references against a new directory, so the
    /// whole set is rebuilt rather than re-rooted. That is also how the previous
    /// scene's textures are released: the registry that owned them is dropped,
    /// and a `Texture2D` frees its GPU texture when it goes.
    pub(super) fn reload_textures(&mut self) {
        let state = self.render_state.clone();
        self.renderers.text.clear_bindings();
        self.textures
            .release_models(&mut [&mut self.scene, &mut self.game_scene]);
        self.textures = SceneTextures::for_scene(&state.device, &state.queue, self.file.anchor());
        self.textured_revision = super::TexturedAt {
            history: self.history.revision(),
            prefabs: self.scripts.prefab_revision(),
        };
        self.textures.set_prefabs(self.scripts.prefabs());
        let notes = self.textures.request(&self.world, &mut self.renderers.text);
        self.record_texture_notes(notes);
    }

    /// Asks again for whatever the world references, after an edit that could
    /// have changed it.
    pub(super) fn refresh_textures(&mut self) {
        // Behind the same gate as the textures: an edit, or a prefab arriving.
        //
        // Scripts used to be asked every frame, because a prefab was only
        // discovered once a compiled script's export named it, which happens
        // frames after the scene opened without touching the world. Opening a
        // project now asks for every script, prefab and profile in it, and the
        // script loader asks again for anything not yet asked for each time it
        // is polled, so there is nothing left for a frame to discover. Asking
        // anyway walked the whole world every frame: 2.5 ms idle and 6 ms while
        // Orbital Baked played, in a release build.
        // A prefab the watcher read again may have changed under instances
        // placed in this scene, which follow it before anything is redrawn.
        if self.textured_revision.prefabs != self.scripts.prefab_revision() {
            self.follow_prefab_changes();
        }
        let now = super::TexturedAt {
            history: self.history.revision(),
            prefabs: self.scripts.prefab_revision(),
        };
        if self.textured_revision == now {
            return;
        }
        self.refresh_scripts();
        if self.textured_revision.prefabs != now.prefabs {
            self.textures.set_prefabs(self.scripts.prefabs());
        }
        self.textured_revision = now;
        let notes = self.textures.request(&self.world, &mut self.renderers.text);
        self.record_texture_notes(notes);
    }

    /// Asks again for whatever scripts the world names, after an edit that
    /// could have changed it.
    ///
    /// Shares `textured_revision` deliberately: both ask "has anything changed
    /// since we last looked", and two counters that must agree is one more
    /// thing to keep in step than there is any reason for.
    fn refresh_scripts(&mut self) {
        let notes = self.scripts.request(&self.world, self.scene.components());
        self.record_script_notes(notes);
    }

    /// Points the scripts at the open scene's directory and asks for its
    /// sources.
    ///
    /// Rebuilt rather than re-rooted for the same reason the textures are: a
    /// new scene resolves its references somewhere else, and the previous
    /// scene's sources and running instances go when the old one drops.
    pub(super) fn reload_scripts(&mut self) {
        self.scripts = SceneScripts::for_scene(self.file.anchor());
        let notes = self.scripts.request(&self.world, self.scene.components());
        self.record_script_notes(notes);
    }
}
