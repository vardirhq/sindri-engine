//! What the player needs from the platform it runs on: a sound device and
//! somewhere to keep a save, each the browser's or the desktop's.

#[cfg(target_arch = "wasm32")]
use sindri_platform::BrowserAudioBackend;

use crate::error::PlayerError;

/// The sound device a platform plays through.
#[cfg(target_arch = "wasm32")]
pub(crate) type Audio = BrowserAudioBackend;
#[cfg(not(target_arch = "wasm32"))]
pub(crate) type Audio = sindri_platform::MaybeAudio<sindri_platform::NativeAudioBackend>;

#[cfg(target_arch = "wasm32")]
#[allow(clippy::unnecessary_wraps)]
pub(crate) fn audio_backend() -> Result<Audio, PlayerError> {
    Ok(BrowserAudioBackend::new())
}

#[cfg(not(target_arch = "wasm32"))]
#[allow(clippy::unnecessary_wraps)]
pub(crate) fn audio_backend() -> Result<Audio, PlayerError> {
    Ok(sindri_platform::MaybeAudio::open_or_silent(
        sindri_platform::NativeAudioBackend::new,
    ))
}

/// Where a project's save is kept: the page's storage in a browser, a file
/// beside where the player was run natively, or this person's own folder for
/// a packaged game. Named by the project's entry
/// scene, because every game on one site shares one origin's storage, and a
/// save keyed by anything less is a save another game overwrites.
pub(crate) fn save_backend(entry_scene: &str) -> Box<dyn sindri_platform::SaveBackend> {
    let stem = entry_scene
        .rsplit('/')
        .next()
        .unwrap_or(entry_scene)
        .trim_end_matches(".scene");
    #[cfg(target_arch = "wasm32")]
    {
        Box::new(sindri_platform::BrowserSaves::under(&format!(
            "sindri.{stem}.save"
        )))
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let file = format!("{stem}-save.json");
        let data = crate::PLAYING
            .get()
            .and_then(|playing| playing.data.as_ref());
        Box::new(sindri_platform::FileSaves::at(data.map_or_else(
            || std::path::PathBuf::from(&file),
            |data| data.join(&file),
        )))
    }
}
