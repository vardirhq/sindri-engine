//! Turning a project into a folder a person can unpack and double-click.
//!
//! ```text
//! My Game/
//!   My Game.exe        the player, renamed, with the game's icon
//!   game/sindri.toml   what the player reads
//!   game/assets/       only what the game uses
//! ```
//!
//! Nothing is compiled. The player is one ready-made program that plays any
//! project, and a packaged game is an ordinary project folder beside it, read
//! by the same code that reads one during development.

use std::borrow::Cow;
use std::path::{Path, PathBuf};

use sindri_core::{AssetId, DesktopSettings};

use crate::gather::ProjectExport;
use crate::write::{ExportError, create};

/// Where the player finds the game it was packaged with, beside itself.
pub const GAME_DIRECTORY: &str = "game";

/// The packaged copy of the project's icon, whatever it was called.
const ICON_FILE: &str = "icon.png";

/// Third-party notices, copied along when they sit beside the player.
pub(crate) const NOTICES_FILE: &str = "THIRD-PARTY-NOTICES.txt";

/// A desktop system a game can be packaged for.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DesktopTarget {
    Windows,
    Linux,
}

impl DesktopTarget {
    /// The name the command line and the players' folder use.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Windows => "windows",
            Self::Linux => "linux",
        }
    }

    /// The player's file name on this system.
    #[must_use]
    pub const fn player_file(self) -> &'static str {
        match self {
            Self::Windows => "sindri-player.exe",
            Self::Linux => "sindri-player",
        }
    }
}

/// What packaging for a desktop produced.
#[derive(Debug)]
pub struct WrittenDesktop {
    /// The folder to hand out.
    pub root: PathBuf,
    /// The program a player starts.
    pub executable: PathBuf,
    pub files: usize,
    /// The game's own bytes, without the player.
    pub bytes: u64,
}

/// The `sindri.toml` a packaged game carries: what a run reads, and no more.
#[derive(serde::Serialize)]
struct PackagedProject<'a> {
    format_version: u32,
    project: PackagedSection<'a>,
    assets: PackagedAssets<'a>,
    desktop: DesktopSettings,
}

#[derive(serde::Serialize)]
struct PackagedSection<'a> {
    name: &'a str,
    main_scene: String,
    scenes: Vec<String>,
}

#[derive(serde::Serialize)]
struct PackagedAssets<'a> {
    include: &'a [String],
}

/// A file of a packaged game: its path in the game's folder, and what it holds.
pub(crate) type GameFile<'a> = (String, Cow<'a, [u8]>);

impl ProjectExport {
    /// What the game's folder and program are called: its name, without what
    /// a file name cannot hold.
    #[must_use]
    pub fn file_name(&self) -> String {
        let kept: String = self
            .name
            .chars()
            .map(|c| {
                if c.is_alphanumeric() || " -_'!&()".contains(c) {
                    c
                } else {
                    ' '
                }
            })
            .collect();
        let name = kept.split_whitespace().collect::<Vec<_>>().join(" ");
        // Windows keeps a few names for devices, whatever follows them.
        let reserved = ["con", "prn", "aux", "nul"].contains(&name.to_lowercase().as_str());
        if name.is_empty() || reserved {
            "Game".to_owned()
        } else {
            name
        }
    }

    /// Packages this project into its own folder under `out`, with `player` as
    /// its program.
    ///
    /// # Errors
    /// A player that is not one for `target`, or a file that will not write.
    pub fn write_desktop(
        &self,
        out: &Path,
        player: &Path,
        target: DesktopTarget,
    ) -> Result<WrittenDesktop, ExportError> {
        let program =
            std::fs::read(player).map_err(|error| ExportError::unreadable(player, &error))?;
        let program = match target {
            DesktopTarget::Windows => {
                crate::windows::dress(&program, &self.name, self.icon.as_deref())?
            }
            DesktopTarget::Linux if program.starts_with(b"\x7fELF") => program,
            DesktopTarget::Linux => {
                return Err(ExportError::Project(format!(
                    "{} is not a Linux program",
                    player.display()
                )));
            }
        };

        let name = self.file_name();
        let root = out.join(&name);
        let game = root.join(GAME_DIRECTORY);
        // Cleared first, so a file the game stopped using stops shipping. Only
        // a folder an export made is: one that holds a project's manifest.
        if game.exists() {
            if !game.join("sindri.toml").is_file() {
                return Err(ExportError::Project(format!(
                    "{} is in the way, and no export made it",
                    game.display()
                )));
            }
            std::fs::remove_dir_all(&game)
                .map_err(|error| ExportError::unwritable(&game, &error))?;
        }
        create(&game.join("assets"))?;
        for (name, bytes) in self.packaged_files()? {
            write(&game.join(name), &bytes)?;
        }
        let notices = player.with_file_name(NOTICES_FILE);
        if let Ok(text) = std::fs::read(&notices) {
            write(&root.join(NOTICES_FILE), &text)?;
        }

        let executable = root.join(match target {
            DesktopTarget::Windows => format!("{name}.exe"),
            DesktopTarget::Linux => name,
        });
        write(&executable, &program)?;
        allow_running(&executable)?;
        Ok(WrittenDesktop {
            root,
            executable,
            files: self.assets.len(),
            bytes: self.assets.iter().map(|a| a.bytes.len() as u64).sum(),
        })
    }

    /// The project as a packaged game carries it: every file, by its path in
    /// the game's folder.
    pub(crate) fn packaged_files(&self) -> Result<Vec<GameFile<'_>>, ExportError> {
        let mut files = vec![(
            "sindri.toml".to_owned(),
            Cow::Owned(self.packaged()?.into_bytes()),
        )];
        if let Some(icon) = &self.icon {
            files.push((ICON_FILE.to_owned(), Cow::Borrowed(icon.as_slice())));
        }
        for asset in &self.assets {
            // An asset ID cannot leave its folder; a name that is not one
            // must not be joined onto a path.
            let id = AssetId::new(&asset.id)
                .map_err(|error| ExportError::Project(format!("{}: {error}", asset.id)))?;
            files.push((
                format!("assets/{id}"),
                Cow::Borrowed(asset.bytes.as_slice()),
            ));
        }
        Ok(files)
    }

    fn packaged(&self) -> Result<String, ExportError> {
        let scene = |id: &str| format!("assets/{id}");
        let main = self
            .scene_id()
            .ok_or_else(|| ExportError::Project("the project ships no scene".to_owned()))?;
        toml::to_string(&PackagedProject {
            format_version: 1,
            project: PackagedSection {
                name: &self.name,
                main_scene: scene(main),
                scenes: self
                    .scene_ids()
                    .filter(|id| *id != main)
                    .map(scene)
                    .collect(),
            },
            assets: PackagedAssets {
                include: &self.stylesheets,
            },
            desktop: DesktopSettings {
                icon: self.icon.as_ref().map(|_| ICON_FILE.to_owned()),
                ..self.desktop.clone()
            },
        })
        .map_err(|error| ExportError::Project(error.to_string()))
    }
}

fn write(path: &Path, bytes: &[u8]) -> Result<(), ExportError> {
    if let Some(parent) = path.parent() {
        create(parent)?;
    }
    std::fs::write(path, bytes).map_err(|error| ExportError::unwritable(path, &error))
}

#[cfg(unix)]
fn allow_running(path: &Path) -> Result<(), ExportError> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755))
        .map_err(|error| ExportError::unwritable(path, &error))
}

#[cfg(not(unix))]
#[allow(clippy::unnecessary_wraps)]
fn allow_running(_path: &Path) -> Result<(), ExportError> {
    Ok(())
}
