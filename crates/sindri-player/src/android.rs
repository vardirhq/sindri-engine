//! The game an APK carries, on a phone.
//!
//! An APK is an archive, and a project is read from a folder by the same code
//! everywhere, so the game is unpacked into the app's own storage the first
//! time it starts and again when an update brings another. Its save and what
//! it writes go beside that folder, where Android keeps them until the app is
//! removed.

use std::io::Read as _;
use std::path::{Path, PathBuf};

use sindri_desktop::{AndroidApp, WindowManagerFlags};

use crate::native::{GAME_DIRECTORY, Playing};
use crate::{PLAYING, player::Player};

/// What `sindri project export` calls the list of the game's files: a line
/// that differs whenever any of them does, then each file's path.
const INDEX: &str = "game.txt";

/// Plays the game packaged with `app`, then ends the process.
///
/// Android keeps a process around after its activity closes and starts the
/// next one in it, which an event loop cannot survive.
pub fn run_android(app: AndroidApp) {
    android_logger::init_once(
        android_logger::Config::default()
            .with_max_level(log::LevelFilter::Info)
            .with_tag("sindri"),
    );
    std::panic::set_hook(Box::new(|panic| log::error!("{panic}")));
    let code = match play(app) {
        Ok(()) => 0,
        Err(error) => {
            log::error!("{error}");
            1
        }
    };
    std::process::exit(code);
}

fn play(app: AndroidApp) -> Result<(), String> {
    let data = app
        .internal_data_path()
        .ok_or("Android gave the game nowhere to keep its files")?;
    let playing = Playing {
        directory: unpack(&app, &data)?,
        data: Some(data),
    };
    let window = playing.window()?;
    // A game is watched as much as touched: the screen stays on, and what the
    // system draws around the window goes.
    app.set_window_flags(
        WindowManagerFlags::KEEP_SCREEN_ON | WindowManagerFlags::FULLSCREEN,
        WindowManagerFlags::empty(),
    );
    let _ = PLAYING.set(playing);
    sindri_desktop::run_android::<Player>(app, window).map_err(|error| error.diagnostic())
}

/// The packaged game as a folder in `data`, written there unless it already is.
fn unpack(app: &AndroidApp, data: &Path) -> Result<PathBuf, String> {
    let index = String::from_utf8(packaged(app, INDEX)?).map_err(|error| error.to_string())?;
    let directory = data.join(GAME_DIRECTORY);
    let written = data.join(INDEX);
    if std::fs::read_to_string(&written).is_ok_and(|before| before == index) {
        return Ok(directory);
    }
    let failed = |path: &Path, error: std::io::Error| format!("{}: {error}", path.display());
    // The list goes first and comes back last, so being stopped half way
    // through leaves a game that is unpacked again rather than half a one.
    let _ = std::fs::remove_file(&written);
    if directory.exists() {
        std::fs::remove_dir_all(&directory).map_err(|error| failed(&directory, error))?;
    }
    for name in index.lines().skip(1) {
        let path = directory.join(name);
        if let Some(folder) = path.parent() {
            std::fs::create_dir_all(folder).map_err(|error| failed(folder, error))?;
        }
        let bytes = packaged(app, &format!("{GAME_DIRECTORY}/{name}"))?;
        std::fs::write(&path, bytes).map_err(|error| failed(&path, error))?;
    }
    std::fs::write(&written, &index).map_err(|error| failed(&written, error))?;
    Ok(directory)
}

fn packaged(app: &AndroidApp, name: &str) -> Result<Vec<u8>, String> {
    let path = std::ffi::CString::new(name).map_err(|error| error.to_string())?;
    let mut asset = app
        .asset_manager()
        .open(&path)
        .ok_or_else(|| format!("{name} is not in the package"))?;
    let mut bytes = Vec::with_capacity(asset.length());
    asset
        .read_to_end(&mut bytes)
        .map_err(|error| format!("{name}: {error}"))?;
    Ok(bytes)
}
