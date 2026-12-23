//! `sindri project export`, run as a person or an agent runs it.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn example() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/one-button")
}

fn export(args: &[&str], paths: &[(&str, &Path)]) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_sindri"));
    command
        .args(["project", "export"])
        .arg(example())
        .args(args);
    for (flag, path) in paths {
        command.arg(flag).arg(path);
    }
    command.output().expect("sindri runs")
}

#[test]
fn a_game_comes_out_as_a_folder_and_a_zip() {
    let out = tempfile::tempdir().unwrap();
    let player = out.path().join("player");
    std::fs::write(&player, b"\x7fELF player").unwrap();
    let place = out.path().join("made");
    let output = export(
        &["--target", "linux", "--format", "json"],
        &[("--player", &player), ("--out", &place)],
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["schema_version"], 1);
    assert_eq!(report["target"], "linux");
    for made in ["folder", "start", "archive"] {
        let path = Path::new(report[made].as_str().unwrap());
        assert!(path.exists() && path.starts_with(&place), "{report}");
    }
    let folder = Path::new(report["folder"].as_str().unwrap());
    assert!(folder.join("game/sindri.toml").is_file());
}

#[test]
fn a_page_can_be_put_at_any_address() {
    let out = tempfile::tempdir().unwrap();
    let player = out.path().join("pkg");
    std::fs::create_dir_all(player.join("snippets/inline")).unwrap();
    for file in [
        "sindri_player.js",
        "sindri_player_bg.wasm",
        "sindri_player.d.ts",
        "snippets/inline/audio.js",
    ] {
        std::fs::write(player.join(file), "x").unwrap();
    }
    let output = export(
        &["--target", "web", "--format", "json"],
        &[("--player", &player), ("--out", out.path())],
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let folder = Path::new(report["folder"].as_str().unwrap());
    let page = std::fs::read_to_string(folder.join("index.html")).unwrap();
    assert!(page.contains("<base href=\"./\">"));
    assert!(folder.join("pkg/snippets/inline/audio.js").is_file());
    assert!(!folder.join("pkg/sindri_player.d.ts").exists());
}

#[test]
fn what_is_missing_is_said_with_how_to_get_it() {
    let out = tempfile::tempdir().unwrap();
    let output = export(&["--target", "windows"], &[("--out", out.path())]);
    assert_eq!(output.status.code(), Some(1));
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(
        error.contains("--player") && error.contains("cargo build"),
        "{error}"
    );

    let output = export(&["--target", "amiga"], &[]);
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success());
    assert!(error.contains("windows, linux, web or android"), "{error}");
}
