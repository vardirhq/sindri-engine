//! What the Export window asks of a project before it can export one.

use sindri_export::{Instead, PackageTarget, find_player, package};

/// The window hands over whatever was picked, so a wrong pick has to be told
/// apart here rather than found in a game that will not start.
#[test]
fn a_folder_that_is_not_a_web_player_is_not_taken_for_one() {
    let folder = tempfile::tempdir().unwrap();
    assert!(find_player(PackageTarget::Web, Some(folder.path())).is_err());
    std::fs::write(folder.path().join("sindri_player_bg.wasm"), "").unwrap();
    assert!(find_player(PackageTarget::Web, Some(folder.path())).is_ok());
    let missing = package(
        &folder.path().join("no-project"),
        PackageTarget::Web,
        folder.path(),
        Instead {
            player: Some(folder.path()),
            key: None,
        },
    );
    assert!(missing.is_err());
}
