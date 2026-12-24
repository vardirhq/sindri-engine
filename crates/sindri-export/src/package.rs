//! A game somebody else can play, without a compiler: the whole of what
//! `sindri project export` and the editor's Export window do.
//!
//! Finds the ready-made player for the system asked for, which ships beside
//! the running program in `players/<target>/`, packages the project with it,
//! and zips the result into one file to upload.

use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::{DesktopTarget, HOST_DIRECTORY, ProjectExport, zip_folder};

/// What a game can be exported for.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PackageTarget {
    Web,
    Desktop(DesktopTarget),
    Android,
}

/// What to use instead of what came with this program, where it matters.
#[derive(Clone, Copy, Debug, Default)]
pub struct Instead<'a> {
    /// The player.
    pub player: Option<&'a Path>,
    /// The file with the key that signs an Android app, made if it is not
    /// there. Unsaid, it is [`android_key_file`]'s.
    pub key: Option<&'a Path>,
}

impl PackageTarget {
    /// The target `name` means on a command line.
    ///
    /// # Errors
    /// A name that is none of them.
    pub fn parse(name: &str) -> Result<Self, String> {
        match name {
            "web" => Ok(Self::Web),
            "windows" => Ok(Self::Desktop(DesktopTarget::Windows)),
            "linux" => Ok(Self::Desktop(DesktopTarget::Linux)),
            "android" => Ok(Self::Android),
            other => Err(format!(
                "--target takes windows, linux, web or android, not {other}"
            )),
        }
    }

    /// Its name on a command line, and that of its folder of players.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Web => "web",
            Self::Desktop(target) => target.name(),
            Self::Android => "android",
        }
    }
}

/// What packaging made.
#[derive(Clone, Debug, Serialize)]
pub struct Packaged {
    pub name: String,
    pub target: &'static str,
    /// The folder the game is in.
    pub folder: PathBuf,
    /// What starts it: a program, a page, or the app itself.
    pub start: PathBuf,
    /// The one file to hand out.
    pub archive: PathBuf,
    pub archive_bytes: u64,
    pub assets: usize,
    pub asset_bytes: u64,
    /// The key that signed it, if this export made one. It has to be kept: a
    /// phone takes an update only from whoever signed what it has.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub new_key: Option<PathBuf>,
}

/// Where the key that signs Android apps is when nobody says: with this
/// person's own data, so every game they make here is signed by them.
///
/// # Errors
/// A system that does not say where that is.
pub fn android_key_file() -> Result<PathBuf, String> {
    let named = |name: &str| std::env::var_os(name).filter(|value| !value.is_empty());
    let data = if cfg!(windows) {
        named("LOCALAPPDATA").map(PathBuf::from)
    } else {
        named("XDG_DATA_HOME")
            .map(PathBuf::from)
            .or_else(|| named("HOME").map(|home| PathBuf::from(home).join(".local/share")))
    };
    data.map(|data| data.join("sindri").join("android-key.pem"))
        .ok_or_else(|| "this system does not say where to keep a key: name a file (--key)".into())
}

/// Where an export goes when nobody says: beside the project rather than in
/// it, because a project may keep its assets at its root, and a copy of them
/// under there would be read as more of the project.
///
/// # Errors
/// A project that is not there.
pub fn package_beside(project: &Path) -> Result<PathBuf, String> {
    let project = std::fs::canonicalize(project)
        .map_err(|error| format!("{}: {error}", project.display()))?;
    let name = project.file_name().unwrap_or_default().to_string_lossy();
    Ok(project.with_file_name(format!("{name}-export")))
}

/// Packages the project at `project` into `out`: a folder and a zip of it, or
/// for a phone the one file it installs.
///
/// # Errors
/// No player for the target, or a project or a folder that will not do.
pub fn package(
    project: &Path,
    target: PackageTarget,
    out: &Path,
    instead: Instead<'_>,
) -> Result<Packaged, String> {
    let player = find_player(target, instead.player)?;
    let gathered = ProjectExport::gather(project).map_err(|error| error.to_string())?;
    let name = gathered.file_name();
    std::fs::create_dir_all(out).map_err(|error| format!("{}: {error}", out.display()))?;
    // Each target has its own folder, so exporting for one leaves another be.
    let place = out.join(target.name());
    let archive = out.join(format!("{name}-{}.zip", target.name()));
    let (folder, start, assets, asset_bytes, inside) = match target {
        PackageTarget::Web => {
            let folder = place.join(&name);
            let written = gathered
                .write(&folder, "./")
                .map_err(|error| error.to_string())?;
            copy_folder(&player, &folder.join(HOST_DIRECTORY))?;
            let notices = player.join(crate::desktop::NOTICES_FILE);
            if notices.is_file() {
                let to = folder.join(crate::desktop::NOTICES_FILE);
                std::fs::copy(&notices, &to)
                    .map_err(|error| format!("{}: {error}", notices.display()))?;
            }
            let page = folder.join("index.html");
            (folder, page, written.files, written.bytes, None)
        }
        PackageTarget::Desktop(system) => {
            let written = gathered
                .write_desktop(&place, &player, system)
                .map_err(|error| error.to_string())?;
            let inside = Some(name.as_str());
            (
                written.root,
                written.executable,
                written.files,
                written.bytes,
                inside,
            )
        }
        PackageTarget::Android => return app(&gathered, &place, &player, instead.key),
    };
    let archive_bytes = zip_folder(&folder, &archive, inside).map_err(|error| error.to_string())?;
    Ok(Packaged {
        name: gathered.name.clone(),
        target: target.name(),
        folder,
        start,
        archive,
        archive_bytes,
        assets,
        asset_bytes,
        new_key: None,
    })
}

fn app(
    game: &ProjectExport,
    place: &Path,
    players: &Path,
    key: Option<&Path>,
) -> Result<Packaged, String> {
    let key = match key {
        Some(key) => key.to_path_buf(),
        None => android_key_file()?,
    };
    let kept = key.is_file();
    let written = game
        .write_android(place, players, &key)
        .map_err(|error| error.to_string())?;
    Ok(Packaged {
        name: game.name.clone(),
        target: PackageTarget::Android.name(),
        folder: place.to_path_buf(),
        start: written.package.clone(),
        archive: written.package,
        archive_bytes: written.package_bytes,
        assets: written.files,
        asset_bytes: written.bytes,
        new_key: (!kept).then_some(key),
    })
}

/// The player to package: the one named, or the one that came with this
/// program. For the web it is the folder `wasm-pack` made, and for Android one
/// with a folder for each processor.
///
/// # Errors
/// There is none, or the one named is not one.
pub fn find_player(target: PackageTarget, named: Option<&Path>) -> Result<PathBuf, String> {
    let holds_one = |path: &Path| match target {
        PackageTarget::Web => path.join("sindri_player_bg.wasm").is_file(),
        PackageTarget::Desktop(_) => path.is_file(),
        PackageTarget::Android => crate::android::holds_player(path),
    };
    if let Some(named) = named {
        return if holds_one(named) {
            Ok(named.to_path_buf())
        } else {
            Err(format!("{} is not a player for this", named.display()))
        };
    }
    let beside = std::env::current_exe()
        .and_then(std::fs::canonicalize)
        .ok()
        .and_then(|exe| exe.parent().map(Path::to_path_buf))
        .unwrap_or_default()
        .join("players")
        .join(target.name());
    let beside = match target {
        PackageTarget::Web | PackageTarget::Android => beside,
        PackageTarget::Desktop(system) => beside.join(system.player_file()),
    };
    if holds_one(&beside) {
        return Ok(beside);
    }
    let build = match target {
        PackageTarget::Web => {
            "wasm-pack build crates/sindri-player --release --target web --out-dir pkg` and, \
             for browsers without WebGPU, `wasm-pack build crates/sindri-player --release \
             --target web --out-dir pkg/webgl -- --features webgl"
        }
        PackageTarget::Desktop(_) => "cargo build --release -p sindri-player",
        PackageTarget::Android => "python3 scripts/build-android-player.py --out players/android",
    };
    Err(format!(
        "there is no {} player at {}. A Sindri download has one there; in a \
         checkout of the engine, build one with `{build}` and name that (--player)",
        target.name(),
        beside.display()
    ))
}

fn copy_folder(from: &Path, to: &Path) -> Result<(), String> {
    let failed = |path: &Path, error: std::io::Error| format!("{}: {error}", path.display());
    std::fs::create_dir_all(to).map_err(|error| failed(to, error))?;
    for entry in std::fs::read_dir(from).map_err(|error| failed(from, error))? {
        let path = entry.map_err(|error| failed(from, error))?.path();
        // Only what the page asks for: wasm-pack also writes types, a package
        // description and an ignore file.
        let serves = path
            .extension()
            .is_some_and(|kind| kind == "js" || kind == "wasm");
        if path.is_file() && serves {
            let name = path.file_name().unwrap_or_default();
            std::fs::copy(&path, to.join(name)).map_err(|error| failed(&path, error))?;
        } else if path.is_dir() {
            // wasm-bindgen's inline scripts sit in `snippets/`.
            copy_folder(&path, &to.join(path.file_name().unwrap_or_default()))?;
        }
    }
    Ok(())
}
