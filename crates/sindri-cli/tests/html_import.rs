//! `sindri import html` over a page designed in HTML and CSS: imported and
//! laid out, every element with an id lands within a pixel of where
//! Chromium put it (`fixtures/inventory/chromium-boxes.json`, recorded by
//! `record.js` beside it).

use std::path::Path;
use std::process::Command;

#[test]
fn an_imported_page_lays_out_where_a_browser_put_it() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let fixture = root.join("tests/fixtures/inventory");
    let work = tempfile::tempdir().expect("a folder");
    let page = work.path().join("page");
    std::fs::create_dir_all(page.join("fonts")).expect("page folder");
    std::fs::copy(fixture.join("inventory.html"), page.join("inventory.html")).expect("page");
    let fonts = [
        "AlegreyaSC-Bold.ttf",
        "AlegreyaSans-Medium.ttf",
        "AlegreyaSans-Bold.ttf",
    ];
    for font in fonts {
        std::fs::copy(
            root.join("../../game/assets/fonts").join(font),
            page.join("fonts").join(font),
        )
        .expect("font");
    }
    let project = work.path().join("project");
    let imported = Command::new(env!("CARGO_BIN_EXE_sindri"))
        .args(["import", "html"])
        .arg(page.join("inventory.html"))
        .arg("--out")
        .arg(project.join("assets"))
        .args(["--format", "json"])
        .output()
        .expect("sindri runs");
    assert!(
        imported.status.success(),
        "{}",
        String::from_utf8_lossy(&imported.stderr)
    );
    let report: serde_json::Value = serde_json::from_slice(&imported.stdout).expect("JSON");
    assert_eq!(
        report["problems"],
        serde_json::json!([]),
        "the page imports whole"
    );
    let include: Vec<String> = report["include"]
        .as_array()
        .expect("include")
        .iter()
        .map(|file| format!("\"{}\"", file.as_str().expect("a file")))
        .collect();
    std::fs::write(
        project.join("sindri.toml"),
        format!(
            "format_version = 1\n\n[project]\nname = \"Inventory\"\nmain_scene = \"assets/inventory.scene\"\n\n[assets]\ninclude = [{}]\n",
            include.join(", ")
        ),
    )
    .expect("manifest");

    let expected: serde_json::Map<String, serde_json::Value> = serde_json::from_str(
        &std::fs::read_to_string(fixture.join("chromium-boxes.json")).expect("boxes"),
    )
    .expect("JSON");
    let mut play = Command::new(env!("CARGO_BIN_EXE_sindri"));
    play.args(["play", "run"]).arg(&project).args([
        "--steps",
        "wait:0.05",
        "--size",
        "1280x720",
        "--format",
        "json",
    ]);
    for id in expected.keys() {
        play.args(["--track", id]);
    }
    let output = play.output().expect("sindri runs");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stdout)
    );
    let run: serde_json::Value = serde_json::from_slice(&output.stdout).expect("JSON");
    let off = misplaced(&expected, &run);
    assert!(
        off.is_empty(),
        "boxes more than a pixel from Chromium's:\n{}",
        off.join("\n")
    );
}

/// Every expected box more than a pixel from where the run laid it out.
fn misplaced(
    expected: &serde_json::Map<String, serde_json::Value>,
    run: &serde_json::Value,
) -> Vec<String> {
    let mut off = Vec::new();
    for (id, want) in expected {
        let want: Vec<f64> = want
            .as_array()
            .expect("a box")
            .iter()
            .map(|n| n.as_f64().expect("n"))
            .collect();
        let got = &run["boxes"][id];
        let got: Vec<f64> = ["x", "y", "width", "height"]
            .iter()
            .map(|side| got[side].as_f64().unwrap_or(f64::NAN))
            .collect();
        let worst = want
            .iter()
            .zip(&got)
            .map(|(a, b)| (a - b).abs())
            .fold(0.0, f64::max);
        if worst.is_nan() || worst > 1.0 {
            off.push(format!("{id}: Chromium {want:?}, Sindri {got:?}"));
        }
    }
    off
}
