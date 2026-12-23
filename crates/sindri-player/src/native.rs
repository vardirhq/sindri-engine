//! Which project a native player plays, and where it keeps what it writes.
//!
//! Started with a folder, it is a development tool: the save sits where it was
//! started, and what goes wrong is printed. Started beside a `game/` folder,
//! as `sindri project export` lays one out, it *is* the game: it plays that
//! without being told, and its save and its log go where this person's
//! programs keep such things, because the game's own folder may be read-only.

#[cfg(not(target_os = "android"))]
use std::ffi::OsString;
use std::path::{Path, PathBuf};

use sindri_desktop::{WindowConfig, WindowIcon};

/// Where a packaged game sits, beside its program.
pub(crate) const GAME_DIRECTORY: &str = "game";

/// The project being played, settled once before the window opens.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Playing {
    pub(crate) directory: PathBuf,
    /// Where a packaged game keeps its save and its log.
    pub(crate) data: Option<PathBuf>,
}

impl Playing {
    /// The folder named on the command line, or the game beside the program.
    #[cfg(not(target_os = "android"))]
    pub(crate) fn find() -> Result<Self, String> {
        if let Some(directory) = std::env::args_os().nth(1) {
            return Ok(Self::folder(directory));
        }
        let beside = std::env::current_exe()
            .ok()
            .and_then(|exe| exe.parent().map(|folder| folder.join(GAME_DIRECTORY)))
            .filter(|game| game.join("sindri.toml").is_file())
            .ok_or("usage: sindri-player <project directory>")?;
        let name = sindri_runtime::project::desktop(&beside)?.0;
        Ok(Self {
            data: data_directory(&name, |variable| std::env::var_os(variable)),
            directory: beside,
        })
    }

    #[cfg(not(target_os = "android"))]
    pub(crate) fn folder(directory: impl Into<PathBuf>) -> Self {
        Self {
            directory: directory.into(),
            data: None,
        }
    }

    /// The window the project asks for.
    pub(crate) fn window(&self) -> Result<WindowConfig, String> {
        let (title, settings) = sindri_runtime::project::desktop(&self.directory)?;
        let icon =
            settings
                .icon
                .as_ref()
                .and_then(|icon| match read_icon(&self.directory.join(icon)) {
                    Ok(icon) => Some(icon),
                    // A game without its icon still plays.
                    Err(error) => {
                        log::warn!("{icon}: {error}");
                        None
                    }
                });
        Ok(WindowConfig {
            title,
            width: settings.width,
            height: settings.height,
            fullscreen: settings.fullscreen,
            icon,
            ..WindowConfig::default()
        })
    }
}

fn read_icon(path: &Path) -> Result<WindowIcon, String> {
    use sindri_assets::{AssetBytes, AssetDecoder, TextureAssetDecoder};
    let bytes = std::fs::read(path).map_err(|error| error.to_string())?;
    let id = sindri_core::AssetId::new("icon.png").map_err(|error| error.to_string())?;
    let image = TextureAssetDecoder
        .decode(AssetBytes::new(id, bytes))
        .map_err(|error| error.to_string())?;
    Ok(WindowIcon {
        rgba: image.rgba8().to_vec(),
        width: image.width(),
        height: image.height(),
    })
}

/// Where this system keeps what the program called `name` writes, for the
/// person playing. `None` when the system does not say who that is.
#[cfg(not(target_os = "android"))]
fn data_directory(name: &str, variable: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    let set = |name: &str| {
        variable(name)
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
    };
    let root = if cfg!(target_os = "windows") {
        set("APPDATA")
    } else if cfg!(target_os = "macos") {
        set("HOME").map(|home| home.join("Library/Application Support"))
    } else {
        set("XDG_DATA_HOME").or_else(|| set("HOME").map(|home| home.join(".local/share")))
    }?;
    // The name is whatever the project says, and must stay one folder.
    let folder: String = name
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == ' ' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let folder = folder.trim();
    (!folder.is_empty()).then(|| root.join(folder))
}

/// Starts logging: to the terminal for a project folder, and to `log.txt` for
/// a packaged game, which has no terminal to print to.
#[cfg(not(target_os = "android"))]
pub(crate) fn start_logging(playing: Option<&Playing>) {
    let file = playing
        .and_then(|playing| playing.data.as_ref())
        .and_then(|data| {
            std::fs::create_dir_all(data).ok()?;
            std::fs::File::create(data.join("log.txt")).ok()
        });
    let Some(file) = file else {
        env_logger::init();
        return;
    };
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn"))
        .target(env_logger::Target::Pipe(Box::new(file)))
        .write_style(env_logger::WriteStyle::Never)
        .init();
    let shown = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |panic| {
        log::error!("{panic}");
        shown(panic);
    }));
}

/// Says why the game stopped: in the log, on the terminal if there is one, and
/// in a message on systems where a program started from its icon has none.
#[cfg(not(target_os = "android"))]
pub(crate) fn report(playing: Option<&Playing>, error: &str) {
    log::error!("{error}");
    eprintln!("sindri-player: {error}");
    #[cfg(any(target_os = "windows", target_os = "macos"))]
    if let Some(data) = playing.and_then(|playing| playing.data.as_ref()) {
        rfd::MessageDialog::new()
            .set_level(rfd::MessageLevel::Error)
            .set_title("The game could not run")
            .set_description(format!(
                "{error}\n\nMore is in {}",
                data.join("log.txt").display()
            ))
            .show();
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    let _ = playing;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[cfg(target_os = "linux")]
    fn a_packaged_game_writes_where_the_person_playing_keeps_things() {
        let home = |name: &str| (name == "HOME").then(|| OsString::from("/home/wick"));
        assert_eq!(
            data_directory("Under: the/Lid", home),
            Some(PathBuf::from("/home/wick/.local/share/Under_ the_Lid"))
        );
        let chosen = |name: &str| Some(OsString::from(if name == "HOME" { "/h" } else { "/x" }));
        assert_eq!(
            data_directory("..", chosen),
            Some(PathBuf::from("/x/__")),
            "a name cannot climb out"
        );
        assert_eq!(data_directory("Game", |_| None), None);
    }

    #[test]
    fn the_window_is_the_one_the_project_describes() {
        let root = std::env::temp_dir().join(format!("sindri-window-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let project = "[project]\nname = \"Wide\"\nmain_scene = \"a.scene\"\n";
        std::fs::write(root.join("sindri.toml"), project).unwrap();
        let plain = Playing::folder(&root).window().unwrap();
        assert_eq!((plain.title.as_str(), plain.width), ("Wide", 1280));
        assert!(!plain.fullscreen);

        let icon = "[desktop]\nwidth = 640\nfullscreen = true\nicon = \"missing.png\"\n";
        std::fs::write(root.join("sindri.toml"), format!("{project}{icon}")).unwrap();
        let wide = Playing::folder(&root).window().unwrap();
        assert_eq!((wide.width, wide.height), (640, 720));
        assert!(wide.fullscreen && wide.icon.is_none());
        std::fs::remove_dir_all(&root).unwrap();
    }
}
