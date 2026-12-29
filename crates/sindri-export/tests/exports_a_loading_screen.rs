//! A project's own loading screen: shown instead of the Sindri one, with its
//! files beside the page, and refused with a reason when it cannot be.

use std::path::{Path, PathBuf};

use sindri_export::{ExportError, ProjectExport};

const SCREEN: &str = r#"<style>#hearth { width: 50vw; }</style>
<img id="hearth" src="{{files}}/art/hearth.png" alt="{{name}}">
<script>sindriLoading.hold(); // {{build}} is mine to write</script>"#;

/// The Shapes Lab with a `loading` folder, and `section` in its `sindri.toml`.
fn project_with(section: &str, screen: Option<&str>, name: &str) -> PathBuf {
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../games/shapes-lab");
    let root = std::env::temp_dir().join(format!("sindri-loading-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    copy(&source, &root);
    std::fs::create_dir_all(root.join("loading/art")).expect("a directory");
    std::fs::write(root.join("loading/art/hearth.png"), [137, 80, 78, 71]).expect("it writes");
    if let Some(screen) = screen {
        std::fs::write(root.join("loading/screen.html"), screen).expect("it writes");
    }
    let toml = std::fs::read_to_string(root.join("sindri.toml")).expect("the project reads");
    std::fs::write(root.join("sindri.toml"), format!("{toml}\n{section}\n")).expect("it writes");
    root
}

fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).expect("a directory");
    for entry in std::fs::read_dir(from).expect("the project lists") {
        let entry = entry.expect("an entry");
        let target = to.join(entry.file_name());
        if entry.path().is_dir() {
            copy(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), target).expect("a file copies");
        }
    }
}

fn refused(section: &str, screen: Option<&str>, name: &str) -> String {
    match ProjectExport::gather(&project_with(section, screen, name)) {
        Err(ExportError::Project(message)) => message,
        other => panic!("expected a refusal, got {other:?}"),
    }
}

const SECTION: &str = "[web.loading]\nfolder = \"loading\"";

#[test]
fn a_projects_own_screen_takes_the_place_of_the_sindri_one() {
    let project = project_with(SECTION, Some(SCREEN), "good");
    let export = ProjectExport::gather(&project).expect("the project gathers");
    let out = std::env::temp_dir().join(format!("sindri-loading-out-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&out);
    export.write(&out, "/").expect("the export writes");
    let page = std::fs::read_to_string(out.join("index.html")).expect("the page is there");

    let directory = export.loading.as_ref().expect("a screen").directory();
    assert!(page.contains(&format!(r#"src="{directory}/art/hearth.png""#)));
    assert_eq!(
        std::fs::read(out.join(&directory).join("art/hearth.png")).expect("the picture is there"),
        [137, 80, 78, 71]
    );
    // The host and the page know the wait by this element, whoever draws it.
    assert!(page.contains(r#"<div id="sindri-loading""#) && page.contains("data-own"));
    let told = page.find("window.sindriLoading = {").expect("the calls");
    assert!(told < page.find("sindriLoading.hold(); //").expect("the screen"));
    // None of Sindri's is on it, but what a failure is signed with.
    for gone in [
        "stage sindri",
        "sindri-loading-concept",
        ".forge",
        "sindri-drift",
    ] {
        assert!(!page.contains(gone), "{gone} is still on the page");
    }
    assert!(page.contains(r#"class="signature""#) && page.contains(r#"class="wordmark""#));
    // What a project writes is its own, even when it looks like the page's.
    assert!(page.contains("{{build}} is mine to write"));
    assert_eq!(page.matches("{{").count(), 1);
}

#[test]
fn a_changed_picture_is_served_from_another_folder_and_the_old_one_goes() {
    let project = project_with(SECTION, Some(SCREEN), "changed");
    let out = project.join("out");
    let first = ProjectExport::gather(&project).expect("it gathers");
    first.write(&out, "/").expect("it writes");
    std::fs::write(project.join("loading/art/hearth.png"), [1]).expect("it changes");
    let second = ProjectExport::gather(&project).expect("it gathers");
    second.write(&out, "/").expect("it writes");
    let place = |export: &ProjectExport| out.join(export.loading.as_ref().unwrap().directory());
    assert!(!place(&first).exists() && place(&second).exists());
}

#[test]
fn every_mistake_in_a_screen_is_refused_with_its_reason() {
    assert!(refused(SECTION, None, "missing").contains("has no screen.html in it"));
    assert!(
        refused(SECTION, Some("<!doctype html><html></html>"), "whole").contains("a whole page")
    );
    assert!(
        refused(
            "[web.loading]\nfolder = \"loading\"\nhtml = \"x\"",
            Some(SCREEN),
            "typo"
        )
        .contains("html")
    );
    let both = format!("{SECTION}\n[web.splash]\ntitle = \"x\"");
    assert!(refused(&both, Some(SCREEN), "both").contains("one or the other"));
}
