//! Plays any Sindri project.
//!
//! The one host a project needs and nothing project-specific: in a browser
//! it is the WebAssembly module every export ships (`sindri_player.js`),
//! fetching the project the export wrote beside it; natively it is
//! `sindri-player <project>`, reading the project from its directory. Both
//! fill the same [`ProjectAssets`] and play them the same way, on the shared
//! runtime session every host steps, so a project behaves the same wherever
//! it is played.
//!
//! **There are no game rules here.** What a game does is in its scenes and
//! its Decay scripts.

#[cfg(target_os = "android")]
mod android;
#[cfg(target_arch = "wasm32")]
mod browser;
mod budget;
mod builtins;
mod error;
mod models;
#[cfg(not(target_arch = "wasm32"))]
mod native;
mod platform;
mod player;

#[cfg(target_os = "android")]
pub use android::run_android;
pub use builtins::bind_builtin_textures;
pub use error::PlayerError;
#[cfg(target_os = "android")]
pub use sindri_desktop::AndroidApp;
pub use sindri_runtime::ProjectAssets;

#[cfg(target_arch = "wasm32")]
use sindri_desktop::WindowConfig;

/// The project a native player is playing, settled before its window opens.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) static PLAYING: std::sync::OnceLock<native::Playing> = std::sync::OnceLock::new();

/// Opens a window titled `title` and plays the project in `directory`.
///
/// For a game that ships as its own binary: the game's crate names its
/// project folder and gets the same host every export runs, rather than
/// assembling a window, a session and a renderer of its own that drift from
/// what the player does.
#[cfg(not(any(target_arch = "wasm32", target_os = "android")))]
pub fn run_project(directory: impl Into<std::path::PathBuf>, title: &str) {
    play(Ok(native::Playing::folder(directory)), Some(title));
}

/// Opens the window and plays the project: the folder named on the command
/// line, or the game packaged beside the program.
#[cfg(not(any(target_arch = "wasm32", target_os = "android")))]
pub fn run() {
    play(native::Playing::find(), None);
}

#[cfg(not(any(target_arch = "wasm32", target_os = "android")))]
fn play(playing: Result<native::Playing, String>, title: Option<&str>) {
    native::start_logging(playing.as_ref().ok());
    let known = playing.as_ref().ok().cloned();
    let played = playing.and_then(|playing| {
        let mut window = playing.window()?;
        if let Some(title) = title {
            title.clone_into(&mut window.title);
        }
        let _ = PLAYING.set(playing);
        sindri_desktop::run::<player::Player>(window).map_err(|error| error.diagnostic())
    });
    if let Err(error) = played {
        native::report(known.as_ref(), &error);
        std::process::exit(1);
    }
}

/// Plays the project served beside the page.
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen(start)]
pub fn run() {
    console_error_panic_hook::set_once();
    // After the console's hook, so the page hears of it too.
    sindri_desktop::report_panics();
    let _ = console_log::init_with_level(log::Level::Info);
    if let Err(error) = sindri_desktop::run::<player::Player>(WindowConfig::default()) {
        log::error!("{error}");
    }
}
