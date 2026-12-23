//! Turning a project into an app a phone installs.
//!
//! ```text
//! My Game.apk
//!   AndroidManifest.xml               its name, its ID, which way up it is
//!   lib/<processor>/libsindri_player_android.so    the player
//!   assets/game/sindri.toml, assets/  the packaged project, as on a desktop
//!   assets/game.txt                   the list of those files
//!   resources.arsc, res/              the icon
//! ```
//!
//! Nothing is compiled, and neither Android's tools nor Java are needed: the
//! player is ready made, and what differs between games is written here.

mod chunks;
mod icon;
mod sign;

use std::io::{Cursor, Write as _};
use std::path::{Path, PathBuf};

use sha2::{Digest as _, Sha256};
use sindri_core::Orientation;
use zip::{CompressionMethod, write::SimpleFileOptions};

use self::chunks::{Element, Value, resource};
use crate::desktop::{GAME_DIRECTORY, NOTICES_FILE};
use crate::gather::ProjectExport;
use crate::write::{ExportError, create};

/// The player's library, in a folder named for the processor it is for.
const LIBRARY: &str = "libsindri_player_android.so";
/// The processors a player can be for, by Android's names: nearly every phone
/// first, then the emulator and some tablets.
const PROCESSORS: [&str; 2] = ["arm64-v8a", "x86_64"];
/// Android 8, the first with the sound the player speaks.
const OLDEST: u32 = 26;
const TARGET: u32 = 35;
/// A library is loaded from where it lies in the package, which has to be on
/// a page of memory: 16 KB on new phones, and so 4 KB on the others too.
const PAGE: u16 = 16 * 1024;

/// What packaging for Android produced.
#[derive(Debug)]
pub struct WrittenAndroid {
    /// The package, to install or hand out.
    pub package: PathBuf,
    pub package_bytes: u64,
    pub files: usize,
    /// The game's own bytes, without the player.
    pub bytes: u64,
}

/// Whether `players` has a player for a phone.
pub(crate) fn holds_player(players: &Path) -> bool {
    PROCESSORS
        .iter()
        .any(|processor| players.join(processor).join(LIBRARY).is_file())
}

impl ProjectExport {
    /// Packages this project as `<name>.apk` in `out`, with the libraries in
    /// `players` as its program, signed with the key in the file at `key`,
    /// which is made if it is not there.
    ///
    /// # Errors
    /// No player, a key or an icon that is not one, or a file that will not
    /// write.
    pub fn write_android(
        &self,
        out: &Path,
        players: &Path,
        key: &Path,
    ) -> Result<WrittenAndroid, ExportError> {
        let mut package = Package::new();
        let has_icon = self.icon.is_some();
        let id = self.android.app_id(&self.name);
        package.add(
            "AndroidManifest.xml",
            &chunks::xml(&self.manifest(&id, has_icon)),
        )?;

        let mut players_found = 0;
        for processor in PROCESSORS {
            let path = players.join(processor).join(LIBRARY);
            if !path.is_file() {
                continue;
            }
            let library =
                std::fs::read(&path).map_err(|error| ExportError::unreadable(&path, &error))?;
            if !library.starts_with(b"\x7fELF") {
                return Err(ExportError::Project(format!(
                    "{} is not an Android library",
                    path.display()
                )));
            }
            package.add_plain(&format!("lib/{processor}/{LIBRARY}"), &library, PAGE)?;
            players_found += 1;
        }
        if players_found == 0 {
            return Err(ExportError::Project(format!(
                "{} has no Android player",
                players.display()
            )));
        }

        let files = self.packaged_files()?;
        // What the player compares to know an update from the game it has.
        let mut fingerprint = Sha256::new();
        let mut index = String::new();
        for (name, bytes) in &files {
            fingerprint.update((name.len() as u64).to_le_bytes());
            fingerprint.update(name);
            fingerprint.update((bytes.len() as u64).to_le_bytes());
            fingerprint.update(bytes);
            index.push_str(name);
            index.push('\n');
            package.add(&format!("assets/{GAME_DIRECTORY}/{name}"), bytes)?;
        }
        let fingerprint: String = fingerprint
            .finalize()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        package.add(
            "assets/game.txt",
            format!("{fingerprint}\n{index}").as_bytes(),
        )?;

        if let Some(art) = &self.icon {
            package.add("res/icon.png", &icon::art(art)?)?;
            package.add("res/icon.xml", &chunks::xml(&icon::adaptive(resource(1))))?;
            let table = chunks::table(
                &id,
                &[
                    ("mipmap", "icon", "res/icon.xml"),
                    ("drawable", "icon_art", "res/icon.png"),
                ],
            );
            // Read in place, like a library.
            package.add_plain("resources.arsc", &table, 4)?;
        }
        if let Ok(text) = std::fs::read(players.join(NOTICES_FILE)) {
            package.add(&format!("assets/{NOTICES_FILE}"), &text)?;
        }

        let signed = sign::signed(&package.finish()?, &sign::key(key)?)?;
        create(out)?;
        let path = out.join(format!("{}.apk", self.file_name()));
        std::fs::write(&path, &signed).map_err(|error| ExportError::unwritable(&path, &error))?;
        Ok(WrittenAndroid {
            package: path,
            package_bytes: signed.len() as u64,
            files: self.assets.len(),
            bytes: self.assets.iter().map(|a| a.bytes.len() as u64).sum(),
        })
    }

    /// What Android asks of an app, compiled from what the project says.
    fn manifest(&self, id: &str, has_icon: bool) -> Element {
        let named = |name: &str| ("name", Some(0x0101_0003), Value::Text(name.to_owned()));
        let label = ("label", Some(0x0101_0001), Value::Text(self.name.clone()));
        let way_up = match self.android.orientation {
            // Either way around on its side, or either way around upright, as
            // the phone is held; or all four, where the person allows it.
            Orientation::Landscape => 6,
            Orientation::Portrait => 7,
            Orientation::Any => 13,
        };
        let launcher = Element::new("intent-filter", Vec::new()).holding(vec![
            Element::new("action", vec![named("android.intent.action.MAIN")]),
            Element::new("category", vec![named("android.intent.category.LAUNCHER")]),
        ]);
        let library = Element::new(
            "meta-data",
            vec![
                named("android.app.lib_name"),
                (
                    "value",
                    Some(0x0101_0024),
                    Value::Text("sindri_player_android".to_owned()),
                ),
            ],
        );
        let activity = Element::new(
            "activity",
            vec![
                named("android.app.NativeActivity"),
                label.clone(),
                // Theme.NoTitleBar.Fullscreen, the system's own.
                ("theme", Some(0x0101_0000), Value::Reference(0x0103_0007)),
                ("exported", Some(0x0101_0010), Value::Bool(true)),
                // One task: starting the game again comes back to it.
                ("launchMode", Some(0x0101_001d), Value::Number(2)),
                (
                    "screenOrientation",
                    Some(0x0101_001e),
                    Value::Number(way_up),
                ),
                // Everything that would otherwise close the activity and open
                // another: turning, resizing, a keyboard, the language.
                (
                    "configChanges",
                    Some(0x0101_001f),
                    Value::Flags(0x4000_3fff),
                ),
            ],
        )
        .holding(vec![library, launcher]);
        let mut about = vec![
            label,
            ("hasCode", Some(0x0101_000c), Value::Bool(false)),
            ("allowBackup", Some(0x0101_0280), Value::Bool(true)),
            ("extractNativeLibs", Some(0x0101_04ea), Value::Bool(false)),
            ("appCategory", Some(0x0101_0545), Value::Number(0)),
        ];
        if has_icon {
            about.push(("icon", Some(0x0101_0002), Value::Reference(resource(0))));
        }
        let version = self.android.version;
        Element::new(
            "manifest",
            vec![
                ("package", None, Value::Text(id.to_owned())),
                ("versionCode", Some(0x0101_021b), Value::Number(version)),
                (
                    "versionName",
                    Some(0x0101_021c),
                    Value::Text(version.to_string()),
                ),
            ],
        )
        .holding(vec![
            Element::new(
                "uses-sdk",
                vec![
                    ("minSdkVersion", Some(0x0101_020c), Value::Number(OLDEST)),
                    ("targetSdkVersion", Some(0x0101_0270), Value::Number(TARGET)),
                ],
            ),
            Element::new("application", about).holding(vec![activity]),
        ])
    }
}

/// The archive a package is, before it is signed.
struct Package(zip::ZipWriter<Cursor<Vec<u8>>>);

impl Package {
    fn new() -> Self {
        Self(zip::ZipWriter::new(Cursor::new(Vec::new())))
    }

    fn add(&mut self, name: &str, bytes: &[u8]) -> Result<(), ExportError> {
        self.write(name, bytes, SimpleFileOptions::default())
    }

    /// Adds a file as it is, starting at a multiple of `aligned`.
    fn add_plain(&mut self, name: &str, bytes: &[u8], aligned: u16) -> Result<(), ExportError> {
        let options = SimpleFileOptions::default()
            .compression_method(CompressionMethod::Stored)
            .with_alignment(aligned);
        self.write(name, bytes, options)
    }

    fn write(
        &mut self,
        name: &str,
        bytes: &[u8],
        options: SimpleFileOptions,
    ) -> Result<(), ExportError> {
        let failed = |error: &dyn std::fmt::Display| {
            ExportError::Project(format!("{name} would not go into the package: {error}"))
        };
        let options = options.last_modified_time(zip::DateTime::default());
        self.0
            .start_file(name, options)
            .map_err(|error| failed(&error))?;
        self.0.write_all(bytes).map_err(|error| failed(&error))
    }

    fn finish(self) -> Result<Vec<u8>, ExportError> {
        self.0
            .finish()
            .map(Cursor::into_inner)
            .map_err(|error| ExportError::Project(format!("the package: {error}")))
    }
}
