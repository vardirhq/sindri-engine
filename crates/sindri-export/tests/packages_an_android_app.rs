//! A project packaged as an app: what a phone checks before it installs one.
//! CI reads the same package with Android's own tools.

use std::io::Read as _;
use std::path::{Path, PathBuf};

use sindri_export::{Instead, PackageTarget, Packaged, find_player, package};

const LIBRARY: &str = "libsindri_player_android.so";

struct Workshop {
    _folder: tempfile::TempDir,
    out: PathBuf,
    players: PathBuf,
    key: PathBuf,
}

impl Workshop {
    fn new() -> Self {
        let folder = tempfile::tempdir().unwrap();
        let players = folder.path().join("android");
        std::fs::create_dir_all(players.join("arm64-v8a")).unwrap();
        std::fs::write(
            players.join("arm64-v8a").join(LIBRARY),
            b"\x7fELF and the rest",
        )
        .unwrap();
        Self {
            out: folder.path().join("games"),
            key: folder.path().join("keys/mine.pem"),
            players,
            _folder: folder,
        }
    }

    fn package(&self) -> Result<Packaged, String> {
        let game = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/one-button");
        package(
            &game,
            PackageTarget::Android,
            &self.out,
            Instead {
                player: Some(&self.players),
                key: Some(&self.key),
            },
        )
    }
}

/// The block between a package's files and its directory that Android reads
/// the signature from, found by the words it ends with.
fn signing_block(package: &[u8]) -> &[u8] {
    let magic = b"APK Sig Block 42";
    let end = package
        .windows(magic.len())
        .position(|window| window == magic)
        .expect("it is signed");
    let size = u64::from_le_bytes(package[end - 8..end].try_into().unwrap());
    let size = usize::try_from(size).unwrap();
    &package[end + magic.len() - size..end]
}

#[test]
fn an_app_holds_the_player_and_the_game_and_is_signed() {
    let workshop = Workshop::new();
    let made = workshop.package().expect("the game packages");
    assert_eq!(made.archive, made.start, "the app is the whole of it");
    assert_eq!(made.archive.extension().unwrap(), "apk");
    let bytes = std::fs::read(&made.archive).unwrap();
    assert!(signing_block(&bytes).len() > 200);

    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(&bytes)).unwrap();
    let library = archive
        .by_name(&format!("lib/arm64-v8a/{LIBRARY}"))
        .unwrap();
    assert_eq!(library.compression(), zip::CompressionMethod::Stored);
    assert_eq!(
        library.data_start().unwrap() % 16384,
        0,
        "loaded where it lies, so on a page"
    );
    drop(library);

    let mut listed = String::new();
    archive
        .by_name("assets/game.txt")
        .unwrap()
        .read_to_string(&mut listed)
        .unwrap();
    let files: Vec<_> = listed.lines().skip(1).collect();
    assert!(files.contains(&"sindri.toml"));
    for file in files {
        assert!(
            archive.by_name(&format!("assets/game/{file}")).is_ok(),
            "{file} is listed, so it is there"
        );
    }
    assert!(archive.by_name("AndroidManifest.xml").is_ok());
}

/// A phone takes an update only from whoever signed what it has.
#[test]
fn the_same_key_signs_the_next_one() {
    let workshop = Workshop::new();
    let first = workshop.package().unwrap();
    assert_eq!(first.new_key.as_deref(), Some(workshop.key.as_path()));
    let key = std::fs::read(&workshop.key).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        let mode = std::fs::metadata(&workshop.key)
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o077, 0, "nobody else reads it");
    }
    let second = workshop.package().unwrap();
    assert_eq!(second.new_key, None);
    assert_eq!(std::fs::read(&workshop.key).unwrap(), key);

    std::fs::write(&workshop.key, "not a key").unwrap();
    let problem = workshop.package().unwrap_err();
    assert!(problem.contains("mine.pem"), "{problem}");
    assert_eq!(std::fs::read(&workshop.key).unwrap(), b"not a key");
}

#[test]
fn a_folder_without_a_phones_player_is_not_one() {
    let workshop = Workshop::new();
    let nothing = workshop.players.join("arm64-v8a");
    assert!(find_player(PackageTarget::Android, Some(&nothing)).is_err());
    assert!(find_player(PackageTarget::Android, Some(&workshop.players)).is_ok());
}
