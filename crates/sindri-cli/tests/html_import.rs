//! The HTML import benchmark (`docs/html-benchmark.md`): every screen under
//! `fixtures/html/` is imported with `sindri import html`, laid out, and
//! every element with an id must land within a pixel of where Chromium put it
//! (`<screen>/chromium-boxes.json`, recorded by `fixtures/html/record.js`).
//!
//! A screen's `known-gaps.txt` lists what is off today, one per line with
//! the reason after it: an element's id, or `line:N` for an import problem
//! reported at line N of the page. It is a ratchet: anything off that is
//! not listed fails, and so does anything listed that now lands, so the
//! list only ever shrinks.

use std::collections::BTreeSet;
use std::path::Path;
use std::process::Command;

type Boxes = serde_json::Map<String, serde_json::Value>;

#[test]
fn imported_screens_lay_out_where_a_browser_put_them() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut screens: Vec<_> = std::fs::read_dir(root.join("tests/fixtures/html"))
        .expect("fixtures")
        .map(|entry| entry.expect("an entry").path())
        .filter(|path| path.join("page.html").exists())
        .collect();
    screens.sort();
    assert!(!screens.is_empty(), "no screens");
    let failures: Vec<String> = screens
        .iter()
        .filter_map(|screen| check(root, screen).err())
        .collect();
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}

/// Imports and lays out one screen, comparing it against Chromium's boxes
/// and its noted gaps.
fn check(root: &Path, screen: &Path) -> Result<(), String> {
    let name = screen.file_name().expect("a name").to_string_lossy();
    let work = tempfile::tempdir().expect("a folder");
    let page = work.path().join("page");
    std::fs::create_dir_all(page.join("fonts")).expect("page folder");
    let html = std::fs::read_to_string(screen.join("page.html")).expect("page");
    std::fs::write(page.join("page.html"), &html).expect("page");
    for font in fonts(&html) {
        std::fs::copy(
            root.join("../../fixtures/causeway/assets/fonts")
                .join(&font),
            page.join("fonts").join(&font),
        )
        .unwrap_or_else(|_| panic!("{name}: font {font} is not in fixtures/causeway/assets/fonts"));
    }
    let project = work.path().join("project");
    let imported = Command::new(env!("CARGO_BIN_EXE_sindri"))
        .args(["import", "html"])
        .arg(page.join("page.html"))
        .arg("--out")
        .arg(project.join("assets"))
        .args(["--format", "json"])
        .output()
        .expect("sindri runs");
    if !imported.status.success() {
        return Err(format!(
            "{name}: import failed\n{}",
            String::from_utf8_lossy(&imported.stderr)
        ));
    }
    let report: serde_json::Value = serde_json::from_slice(&imported.stdout).expect("JSON");
    let problems: Vec<(String, String)> = report["problems"]
        .as_array()
        .expect("problems")
        .iter()
        .map(|problem| (format!("line:{}", problem["line"]), problem.to_string()))
        .collect();
    let include: Vec<String> = report["include"]
        .as_array()
        .expect("include")
        .iter()
        .map(|file| format!("\"{}\"", file.as_str().expect("a file")))
        .collect();
    std::fs::write(
        project.join("sindri.toml"),
        format!(
            "format_version = 1\n\n[project]\nname = \"{name}\"\nmain_scene = \"assets/page.scene\"\n\n[assets]\ninclude = [{}]\n",
            include.join(", ")
        ),
    )
    .expect("manifest");

    let expected: Boxes = serde_json::from_str(
        &std::fs::read_to_string(screen.join("chromium-boxes.json")).expect("boxes"),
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
    if !output.status.success() {
        return Err(format!(
            "{name}: play failed\n{}",
            String::from_utf8_lossy(&output.stdout)
        ));
    }
    let run: serde_json::Value = serde_json::from_slice(&output.stdout).expect("JSON");
    let gaps = known_gaps(screen);
    let mut off = misplaced(&expected, &run);
    off.extend(problems);
    let mut wrong: Vec<String> = off
        .iter()
        .filter(|(id, _)| !gaps.contains(id))
        .map(|(_, line)| format!("  off (not in known-gaps.txt): {line}"))
        .collect();
    let landed = off.iter().map(|(id, _)| id).collect::<BTreeSet<_>>();
    wrong.extend(
        gaps.iter()
            .filter(|id| !landed.contains(id))
            .map(|id| format!("  {id} lands now: take it out of known-gaps.txt")),
    );
    if wrong.is_empty() {
        Ok(())
    } else {
        Err(format!("{name}:\n{}", wrong.join("\n")))
    }
}

/// The font files a page loads from `fonts/`.
fn fonts(html: &str) -> BTreeSet<String> {
    html.split("url(")
        .skip(1)
        .filter_map(|rest| {
            let url = rest.split(')').next()?.trim_matches(['"', '\'', ' ']);
            url.strip_prefix("fonts/").map(str::to_owned)
        })
        .collect()
}

/// The ids a screen's `known-gaps.txt` notes as off today.
fn known_gaps(screen: &Path) -> BTreeSet<String> {
    std::fs::read_to_string(screen.join("known-gaps.txt"))
        .unwrap_or_default()
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .filter_map(|line| line.split_whitespace().next().map(str::to_owned))
        .collect()
}

/// Every expected box more than a pixel from where the run laid it out, by
/// id, with a line saying where each was.
fn misplaced(expected: &Boxes, run: &serde_json::Value) -> Vec<(String, String)> {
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
            off.push((
                id.clone(),
                format!("{id}: Chromium {want:?}, Sindri {got:?}"),
            ));
        }
    }
    off
}
