//! Fetching a project over HTTP, one kind of asset at a time: the player's
//! source in a browser.
//!
//! Nothing is owned until the fetch source has returned it through
//! `AssetLoader` and the manifest has accepted the bytes, which is the
//! whole point: this proves the static-hosting path rather than proving
//! that `include_bytes!` works in WebAssembly.

use std::{collections::BTreeMap, rc::Rc};

use sindri_assets::{
    AssetDecoder, AssetKind, AssetLoadOutcome, AssetLoadQueueConfig, AssetLoader, AssetManifest,
    AssetSource, AudioAsset, AudioAssetDecoder, FetchAssetSource, FontAssetDecoder,
    MANIFEST_FILE_NAME, ModelAssetDecoder, PrefabAssetDecoder, ProfileAssetDecoder,
    SceneAssetDecoder, SpriteSheetAssetDecoder, TextAssetDecoder, TextureAssetDecoder,
    TileSetAssetDecoder, audio_can_wait,
};
use sindri_core::AssetId;
use sindri_decay::{PrefabSources, ProfileSources, ScriptSources};
use sindri_platform::{BrowserAudioBackend, ClipSource};

use crate::error::PlayerError;
use sindri_runtime::ProjectAssets;

pub(crate) struct BrowserProjectLoader {
    phase: Option<LoadPhase>,
}

pub(crate) enum LoadPhase {
    Manifest(AssetLoader<TextAssetDecoder>),
    Assets(Box<ProjectLoaders>),
}

impl BrowserProjectLoader {
    pub(crate) fn new() -> Result<Self, PlayerError> {
        // Revalidated, because the manifest keeps its URL across deploys while
        // the content directory it names does not survive them.
        let source = FetchAssetSource::new("assets")?.revalidating();
        let mut manifest =
            AssetLoader::new(source, AssetLoadQueueConfig::default(), TextAssetDecoder)?;
        manifest.request(AssetId::new(MANIFEST_FILE_NAME)?)?;
        Ok(Self {
            phase: Some(LoadPhase::Manifest(manifest)),
        })
    }

    /// How many of the project's bytes have arrived, of how many, once the
    /// manifest has said how many there are.
    pub(crate) fn progress(&self) -> Option<(u64, u64)> {
        match self.phase.as_ref()? {
            LoadPhase::Manifest(_) => None,
            LoadPhase::Assets(loaders) => Some((loaders.loaded_bytes, loaders.total_bytes)),
        }
    }

    /// Moves the fetch on, and gives the project once all of it that is needed
    /// from the start is here. `audio` is told of the rest: the music.
    pub(crate) fn poll(
        &mut self,
        audio: Option<&mut BrowserAudioBackend>,
    ) -> Result<Option<ProjectAssets>, PlayerError> {
        let Some(phase) = self.phase.take() else {
            return Ok(None);
        };
        match phase {
            LoadPhase::Manifest(mut loader) => {
                poll_loader(&mut loader)?;
                let id = AssetId::new(MANIFEST_FILE_NAME)?;
                if let Some(text) = loader.get(&id) {
                    let manifest = AssetManifest::from_json(text)?;
                    self.phase = Some(LoadPhase::Assets(Box::new(ProjectLoaders::new(manifest)?)));
                } else {
                    self.phase = Some(LoadPhase::Manifest(loader));
                }
                Ok(None)
            }
            LoadPhase::Assets(mut loaders) => {
                if let Some(project) = loaders.poll()? {
                    if let Some(audio) = audio {
                        loaders.register_late(audio);
                    }
                    Ok(Some(project))
                } else {
                    self.phase = Some(LoadPhase::Assets(loaders));
                    Ok(None)
                }
            }
        }
    }
}

pub(crate) struct ProjectLoaders {
    scene: AssetLoader<SceneAssetDecoder>,
    scripts: AssetLoader<TextAssetDecoder>,
    models: AssetLoader<ModelAssetDecoder>,
    textures: AssetLoader<TextureAssetDecoder>,
    fonts: AssetLoader<FontAssetDecoder>,
    audio: AssetLoader<AudioAssetDecoder>,
    sheets: AssetLoader<SpriteSheetAssetDecoder>,
    tile_sets: AssetLoader<TileSetAssetDecoder>,
    prefabs: AssetLoader<PrefabAssetDecoder>,
    profiles: AssetLoader<ProfileAssetDecoder>,
    styles: AssetLoader<TextAssetDecoder>,
    style_ids: Vec<String>,
    /// Sprite shaders arrive through the same text loader as stylesheets.
    shader_ids: Vec<String>,
    /// Where the music is, for when it is played.
    source: FetchAssetSource,
    /// Kept, because what was asked for is also what has to be collected.
    manifest: AssetManifest,
    /// The bytes of every asset that has arrived, by the manifest's count.
    loaded_bytes: u64,
    /// The bytes of every asset the manifest records.
    total_bytes: u64,
}

/// How many files of one kind are asked for at once.
///
/// The loaders are looked at once a frame, and a file takes several frames to
/// arrive however small it is, so this is what decides how long a project of
/// many small files takes to load. The queue's own default is a number of
/// worker threads; a request in flight costs a browser next to nothing, and
/// over HTTP/2 they share one connection.
const REQUESTS_AT_ONCE: usize = 32;

fn queue_config(manifest: &AssetManifest, kind: AssetKind) -> AssetLoadQueueConfig {
    let capacity = manifest.ids_of(kind).count().max(1);
    AssetLoadQueueConfig::new(REQUESTS_AT_ONCE, capacity)
}

impl ProjectLoaders {
    pub(crate) fn new(manifest: AssetManifest) -> Result<Self, PlayerError> {
        // Where the export put the assets, which the manifest names because it
        // is the one file that is never cached. A project served straight from
        // a source tree says nothing, and then the assets sit beside the
        // manifest as they always have.
        let root = if manifest.content_root().is_empty() {
            "assets".to_owned()
        } else {
            format!("assets/{}", manifest.content_root())
        };
        let source = FetchAssetSource::new(&root)?;
        let config = |kind| queue_config(&manifest, kind);
        let mut scene =
            AssetLoader::new(source.clone(), config(AssetKind::Scene), SceneAssetDecoder)?
                .with_manifest(manifest.clone());
        let mut scripts =
            AssetLoader::new(source.clone(), config(AssetKind::Script), TextAssetDecoder)?
                .with_manifest(manifest.clone());
        let mut textures = AssetLoader::new(
            source.clone(),
            config(AssetKind::Texture),
            TextureAssetDecoder,
        )?
        .with_manifest(manifest.clone());
        let mut models =
            AssetLoader::new(source.clone(), config(AssetKind::Model), ModelAssetDecoder)?
                .with_manifest(manifest.clone());
        let mut fonts =
            AssetLoader::new(source.clone(), config(AssetKind::Font), FontAssetDecoder)?
                .with_manifest(manifest.clone());
        let mut audio =
            AssetLoader::new(source.clone(), config(AssetKind::Audio), AudioAssetDecoder)?
                .with_manifest(manifest.clone());
        let mut sheets = AssetLoader::new(
            source.clone(),
            config(AssetKind::Sheet),
            SpriteSheetAssetDecoder,
        )?
        .with_manifest(manifest.clone());
        let mut tile_sets = AssetLoader::new(
            source.clone(),
            config(AssetKind::TileSet),
            TileSetAssetDecoder,
        )?
        .with_manifest(manifest.clone());
        let mut prefabs = AssetLoader::new(
            source.clone(),
            config(AssetKind::Prefab),
            PrefabAssetDecoder,
        )?
        .with_manifest(manifest.clone());
        let mut profiles = AssetLoader::new(
            source.clone(),
            config(AssetKind::Profile),
            ProfileAssetDecoder,
        )?
        .with_manifest(manifest.clone());
        let mut styles =
            AssetLoader::new(source.clone(), config(AssetKind::Other), TextAssetDecoder)?
                .with_manifest(manifest.clone());

        // From the manifest rather than from a list compiled into this binary.
        // Those lists were the thing that made a project's host something
        // somebody had to hand-write: adding a texture meant editing Rust, and
        // an export could not exist for a project this crate had never heard
        // of. The manifest says what a project is made of, so the host does not
        // have to be told.
        request_kind(&mut scene, &manifest, AssetKind::Scene)?;
        request_kind(&mut scripts, &manifest, AssetKind::Script)?;
        request_kind(&mut textures, &manifest, AssetKind::Texture)?;
        request_kind(&mut models, &manifest, AssetKind::Model)?;
        request_kind(&mut fonts, &manifest, AssetKind::Font)?;
        // All but the music, which comes when it is played.
        for id in audio_at_once(&manifest) {
            audio.request(id.clone())?;
        }
        request_kind(&mut sheets, &manifest, AssetKind::Sheet)?;
        request_kind(&mut tile_sets, &manifest, AssetKind::TileSet)?;
        request_kind(&mut prefabs, &manifest, AssetKind::Prefab)?;
        request_kind(&mut profiles, &manifest, AssetKind::Profile)?;
        let style_ids = manifest
            .ids_of(AssetKind::Other)
            .filter(|id| id.as_str().ends_with(".weave"))
            .map(|id| id.as_str().to_owned())
            .collect::<Vec<_>>();
        let shader_ids = manifest
            .ids_of(AssetKind::Other)
            .filter(|id| id.as_str().ends_with(".wgsl"))
            .map(|id| id.as_str().to_owned())
            .collect::<Vec<_>>();
        for id in style_ids.iter().chain(&shader_ids) {
            styles.request(AssetId::new(id.as_str())?)?;
        }

        let total_bytes = manifest
            .assets()
            .filter(|(id, _)| !waits(&manifest, id))
            .map(|(_, entry)| entry.bytes)
            .sum();
        Ok(Self {
            scene,
            scripts,
            prefabs,
            profiles,
            styles,
            style_ids,
            shader_ids,
            models,
            textures,
            fonts,
            audio,
            sheets,
            tile_sets,
            source,
            manifest,
            loaded_bytes: 0,
            total_bytes,
        })
    }

    fn audio_at_once(&self) -> Result<Vec<(AssetId, AudioAsset)>, PlayerError> {
        let ids: Vec<String> = audio_at_once(&self.manifest)
            .map(ToString::to_string)
            .collect();
        loaded_many(&self.audio, &ids)
    }

    /// Tells `audio` of the clips that were left, and how to get each.
    fn register_late(&self, audio: &mut BrowserAudioBackend) {
        for id in self.manifest.ids_of(AssetKind::Audio) {
            if !waits(&self.manifest, id) {
                continue;
            }
            let (source, clip) = (self.source.clone(), id.clone());
            let fetch: ClipSource = Rc::new(move || {
                let (source, clip) = (source.clone(), clip.clone());
                Box::pin(async move {
                    let bytes = source
                        .load(&clip)
                        .await
                        .map_err(|error| error.to_string())?;
                    AudioAssetDecoder
                        .decode(bytes)
                        .map(AudioAsset::into_bytes)
                        .map_err(|error| error.to_string())
                })
            });
            audio.register_late(id.as_str(), fetch);
        }
    }

    pub(crate) fn poll(&mut self) -> Result<Option<ProjectAssets>, PlayerError> {
        let manifest = &self.manifest;
        self.loaded_bytes += poll_counting(&mut self.scene, manifest)?
            + poll_counting(&mut self.scripts, manifest)?
            + poll_counting(&mut self.models, manifest)?
            + poll_counting(&mut self.textures, manifest)?
            + poll_counting(&mut self.fonts, manifest)?
            + poll_counting(&mut self.audio, manifest)?
            + poll_counting(&mut self.sheets, manifest)?
            + poll_counting(&mut self.tile_sets, manifest)?
            + poll_counting(&mut self.prefabs, manifest)?
            + poll_counting(&mut self.profiles, manifest)?
            + poll_counting(&mut self.styles, manifest)?;

        if self.scene.outstanding()
            + self.scripts.outstanding()
            + self.models.outstanding()
            + self.textures.outstanding()
            + self.fonts.outstanding()
            + self.audio.outstanding()
            + self.sheets.outstanding()
            + self.tile_sets.outstanding()
            + self.prefabs.outstanding()
            + self.profiles.outstanding()
            + self.styles.outstanding()
            != 0
        {
            return Ok(None);
        }

        let ids = |kind| {
            self.manifest
                .ids_of(kind)
                .map(|id| id.as_str().to_owned())
                .collect::<Vec<String>>()
        };
        let scene_ids = ids(AssetKind::Scene);
        if scene_ids.is_empty() {
            return Err(PlayerError::MissingScene);
        }
        let scenes = scene_ids
            .iter()
            .map(|id| loaded(&self.scene, id).map(|scene| (id.clone(), scene)))
            .collect::<Result<Vec<_>, _>>()?;
        let mut scripts = ScriptSources::new();
        for id in ids(AssetKind::Script) {
            let source = loaded(&self.scripts, &id)?;
            scripts.insert(id, source);
        }
        let mut prefabs = PrefabSources::new();
        for id in ids(AssetKind::Prefab) {
            let prefab = loaded(&self.prefabs, &id)?;
            prefabs.insert(id, prefab);
        }
        // Keep original instances: scene entry expands from this library and
        // retains root aliases needed by authored references.
        let mut profiles = ProfileSources::new();
        for id in ids(AssetKind::Profile) {
            let profile = loaded(&self.profiles, &id)?;
            profiles.insert(id, profile);
        }
        let models = loaded_many(&self.models, &ids(AssetKind::Model))?;
        let textures = loaded_many(&self.textures, &ids(AssetKind::Texture))?;
        let fonts = loaded_many(&self.fonts, &ids(AssetKind::Font))?;
        let audio = self.audio_at_once()?;
        let sheets = loaded_many(&self.sheets, &ids(AssetKind::Sheet))?
            .into_iter()
            .map(|(id, sheet)| (id.as_str().to_owned(), sheet))
            .collect();
        let tile_sets = loaded_many(&self.tile_sets, &ids(AssetKind::TileSet))?;
        let style_sources = self
            .style_ids
            .iter()
            .map(|id| loaded(&self.styles, id).map(|source| (id.clone(), source)))
            .collect::<Result<BTreeMap<_, _>, _>>()?;
        let stylesheets = weave::compose_all(&style_sources)
            .map_err(|error| PlayerError::BrowserAsset(error.to_string()))?
            .into_iter()
            .map(|(_, sheet)| sheet)
            .collect();
        let shaders = self
            .shader_ids
            .iter()
            .map(|id| loaded(&self.styles, id).map(|source| (id.clone(), source)))
            .collect::<Result<Vec<_>, _>>()?;
        let asset_count = self.manifest.len();
        Ok(Some(ProjectAssets {
            scenes,
            scripts,
            prefabs,
            profiles,
            models,
            textures,
            fonts,
            audio,
            sheets,
            tile_sets,
            stylesheets,
            shaders,
            asset_count,
        }))
    }
}

/// Whether an asset is a clip that is left until it is played.
fn waits(manifest: &AssetManifest, id: &AssetId) -> bool {
    manifest
        .get(id)
        .is_some_and(|entry| entry.kind == AssetKind::Audio && audio_can_wait(id, entry.bytes))
}

/// The clips that have to be here before the game starts.
fn audio_at_once(manifest: &AssetManifest) -> impl Iterator<Item = &AssetId> {
    manifest
        .ids_of(AssetKind::Audio)
        .filter(|id| !waits(manifest, id))
}

/// Asks for every asset the manifest records of one kind.
pub(crate) fn request_kind<D: AssetDecoder>(
    loader: &mut AssetLoader<D>,
    manifest: &AssetManifest,
    kind: AssetKind,
) -> Result<(), PlayerError> {
    for id in manifest.ids_of(kind) {
        loader.request(id.clone())?;
    }
    Ok(())
}

pub(crate) fn poll_loader<D: AssetDecoder>(loader: &mut AssetLoader<D>) -> Result<(), PlayerError> {
    for outcome in loader.poll() {
        if let AssetLoadOutcome::Failed(error) = outcome {
            return Err(error.into());
        }
    }
    Ok(())
}

/// Moves a loader on, as [`poll_loader`] does, and says how many bytes the
/// assets that arrived amount to, by the manifest's count of each.
fn poll_counting<D: AssetDecoder>(
    loader: &mut AssetLoader<D>,
    manifest: &AssetManifest,
) -> Result<u64, PlayerError> {
    let mut bytes = 0;
    for outcome in loader.poll() {
        match outcome {
            AssetLoadOutcome::Ready(id) => {
                bytes += manifest.get(&id).map_or(0, |entry| entry.bytes);
            }
            AssetLoadOutcome::Failed(error) => return Err(error.into()),
        }
    }
    Ok(bytes)
}

pub(crate) fn loaded<D>(loader: &AssetLoader<D>, id: &str) -> Result<D::Asset, PlayerError>
where
    D: AssetDecoder,
    D::Asset: Clone,
{
    let id = AssetId::new(id)?;
    loader
        .get(&id)
        .cloned()
        .ok_or_else(|| PlayerError::BrowserAsset(format!("'{id}' completed without a value")))
}

pub(crate) fn loaded_many<D>(
    loader: &AssetLoader<D>,
    ids: &[String],
) -> Result<Vec<(AssetId, D::Asset)>, PlayerError>
where
    D: AssetDecoder,
    D::Asset: Clone,
{
    ids.iter()
        .map(|id| {
            let asset_id = AssetId::new(id.clone())?;
            let asset = loader.get(&asset_id).cloned().ok_or_else(|| {
                PlayerError::BrowserAsset(format!("'{asset_id}' completed without a value"))
            })?;
            Ok((asset_id, asset))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::queue_config;
    use sindri_assets::{AssetKind, AssetManifest};
    use sindri_core::AssetId;

    #[test]
    fn a_project_kind_can_exceed_the_default_queue_capacity() {
        let mut manifest = AssetManifest::new();
        for index in 0..65 {
            let id = AssetId::new(format!("textures/asset-{index}.png"))
                .expect("generated IDs are valid");
            manifest.insert_as(id, AssetKind::Texture, b"texture");
        }

        assert_eq!(queue_config(&manifest, AssetKind::Texture).capacity, 65);
        assert_eq!(queue_config(&manifest, AssetKind::Scene).capacity, 1);
        // Two at a time took a game of six hundred pictures most of a minute.
        assert!(queue_config(&manifest, AssetKind::Texture).max_concurrent >= 16);
    }
}
