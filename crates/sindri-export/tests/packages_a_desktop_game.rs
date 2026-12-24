//! A project packaged for the desktop: a folder that plays without the
//! project it came from.

use std::path::{Path, PathBuf};

use sindri_export::{DesktopTarget, Instead, PackageTarget, ProjectExport, package, zip_folder};

fn repository(path: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(path)
}

/// Something that looks like a program to a check of its first bytes.
const LINUX_PROGRAM: &[u8] = b"\x7fELF and the rest of a player";

/// The least a Windows program can be: its headers and one empty section.
fn windows_program() -> Vec<u8> {
    const ALIGNED: usize = 0x200;
    let mut program = vec![0; ALIGNED * 2];
    let mut put = |at: usize, bytes: &[u8]| program[at..at + bytes.len()].copy_from_slice(bytes);
    put(0, b"MZ");
    put(0x3c, &64_u32.to_le_bytes());
    put(64, b"PE\0\0");
    // The file header: 64-bit, one section, 240 bytes of optional header.
    put(68, &0x8664_u16.to_le_bytes());
    put(70, &1_u16.to_le_bytes());
    put(84, &240_u16.to_le_bytes());
    put(86, &0x22_u16.to_le_bytes());
    let optional = 88;
    put(optional, &0x20b_u16.to_le_bytes());
    put(optional + 24, &0x1_4000_0000_u64.to_le_bytes());
    put(optional + 32, &0x1000_u32.to_le_bytes());
    put(optional + 36, &0x200_u32.to_le_bytes());
    put(optional + 56, &0x2000_u32.to_le_bytes());
    put(optional + 60, &0x200_u32.to_le_bytes());
    put(optional + 68, &3_u16.to_le_bytes());
    put(optional + 108, &16_u32.to_le_bytes());
    let section = optional + 240;
    put(section, b".text");
    put(section + 8, &0x200_u32.to_le_bytes());
    put(section + 12, &0x1000_u32.to_le_bytes());
    put(section + 16, &0x200_u32.to_le_bytes());
    put(section + 20, &0x200_u32.to_le_bytes());
    put(section + 36, &0x6000_0020_u32.to_le_bytes());
    program
}

/// A small real game: scenes, a prefab, scripts, sounds and pictures.
fn game() -> ProjectExport {
    ProjectExport::gather(&repository("examples/one-button")).expect("the game gathers")
}

#[test]
fn a_packaged_game_plays_on_its_own() {
    let out = tempfile::tempdir().unwrap();
    let player = out.path().join("sindri-player");
    std::fs::write(&player, LINUX_PROGRAM).unwrap();
    std::fs::write(out.path().join("THIRD-PARTY-NOTICES.txt"), "thanks").unwrap();
    let game = game();

    let written = game
        .write_desktop(out.path(), &player, DesktopTarget::Linux)
        .expect("it packages");
    assert_eq!(written.files, game.assets.len());
    assert_eq!(std::fs::read(&written.executable).unwrap(), LINUX_PROGRAM);
    assert!(written.root.join("THIRD-PARTY-NOTICES.txt").is_file());

    let packaged = written.root.join("game");
    let mut run = sindri_runtime::ProjectRun::open(&packaged, [1280.0, 720.0]).expect("it opens");
    for _ in 0..30 {
        run.step(sindri_runtime::project::STEP).expect("it plays");
    }

    // What a build no longer uses is not left behind by the next one.
    std::fs::write(packaged.join("assets/old.png"), "old").unwrap();
    game.write_desktop(out.path(), &player, DesktopTarget::Linux)
        .expect("it packages again");
    assert!(!packaged.join("assets/old.png").exists());

    // A folder that only happens to be called `game` is somebody's.
    std::fs::remove_file(packaged.join("sindri.toml")).unwrap();
    assert!(
        game.write_desktop(out.path(), &player, DesktopTarget::Linux)
            .is_err()
    );
    assert!(packaged.join("assets").is_dir(), "it was left alone");
}

#[test]
fn a_web_game_carries_the_notices_of_its_player() {
    let out = tempfile::tempdir().unwrap();
    let player = out.path().join("web");
    std::fs::create_dir_all(player.join("webgl")).unwrap();
    for (name, body) in [
        ("webgl/sindri_player.js", "script"),
        ("webgl/sindri_player_bg.wasm", "program"),
        ("sindri_player.js", "script"),
        ("sindri_player_bg.wasm", "program"),
        ("sindri_player.d.ts", "types"),
        ("THIRD-PARTY-NOTICES.txt", "thanks"),
    ] {
        std::fs::write(player.join(name), body).unwrap();
    }
    let made = package(
        &repository("examples/one-button"),
        PackageTarget::Web,
        &out.path().join("games"),
        Instead {
            player: Some(&player),
            key: None,
        },
    )
    .expect("the game packages");
    assert_eq!(
        std::fs::read_to_string(made.folder.join("THIRD-PARTY-NOTICES.txt")).unwrap(),
        "thanks"
    );
    assert!(made.folder.join("pkg/sindri_player_bg.wasm").is_file());
    assert!(!made.folder.join("pkg/sindri_player.d.ts").exists());
    // A browser without WebGPU needs its own player.
    let webgl = made.folder.join("pkg/webgl");
    assert!(webgl.join("sindri_player.js").is_file());
    assert!(webgl.join("sindri_player_bg.wasm").is_file());
}

#[test]
fn a_windows_game_carries_its_own_name_and_icon_and_opens_no_console() {
    let out = tempfile::tempdir().unwrap();
    let player = out.path().join("sindri-player.exe");
    std::fs::write(&player, windows_program()).unwrap();
    let mut game = game();
    game.name = "One: Button?".to_owned();
    game.icon = Some(a_picture());

    let written = game
        .write_desktop(out.path(), &player, DesktopTarget::Windows)
        .expect("it packages");
    assert!(written.executable.ends_with("One Button/One Button.exe"));
    let program = editpe::Image::parse_file(&written.executable).expect("still a program");
    assert_eq!(program.subsystem(), 2, "a windowed program");
    let resources = program.resource_directory().expect("it has resources");
    assert!(resources.get_main_icon().unwrap().is_some());
    let version = resources.get_version_info().unwrap().expect("a name");
    assert_eq!(version.strings[0].strings["ProductName"], "One: Button?");
}

fn a_picture() -> Vec<u8> {
    let mut bytes = std::io::Cursor::new(Vec::new());
    image::DynamicImage::new_rgba8(64, 64)
        .write_to(&mut bytes, image::ImageFormat::Png)
        .unwrap();
    bytes.into_inner()
}

#[test]
fn a_player_for_another_system_is_refused() {
    let out = tempfile::tempdir().unwrap();
    let player = out.path().join("player");
    std::fs::write(&player, LINUX_PROGRAM).unwrap();
    let refused = game().write_desktop(out.path(), &player, DesktopTarget::Windows);
    assert!(refused.unwrap_err().to_string().contains("not a Windows"));
    std::fs::write(&player, windows_program()).unwrap();
    let refused = game().write_desktop(out.path(), &player, DesktopTarget::Linux);
    assert!(refused.unwrap_err().to_string().contains("not a Linux"));
}

#[test]
fn an_archive_is_the_same_every_time_and_keeps_a_program_runnable() {
    let out = tempfile::tempdir().unwrap();
    let folder = out.path().join("folder");
    std::fs::create_dir_all(folder.join("deep")).unwrap();
    std::fs::write(folder.join("Play"), LINUX_PROGRAM).unwrap();
    std::fs::write(folder.join("deep/note.txt"), "words").unwrap();
    let archives = ["a.zip", "b.zip"].map(|name| out.path().join(name));
    for archive in &archives {
        zip_folder(&folder, archive, Some("Top")).unwrap();
    }
    let bytes = archives.each_ref().map(|path| std::fs::read(path).unwrap());
    assert_eq!(bytes[0], bytes[1]);

    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(&bytes[0])).unwrap();
    let mode = |zip: &mut zip::ZipArchive<_>, name| {
        zip.by_name(name).unwrap().unix_mode().unwrap() & 0o777
    };
    assert_eq!(mode(&mut zip, "Top/Play"), 0o755);
    assert_eq!(mode(&mut zip, "Top/deep/note.txt"), 0o644);
}

#[test]
fn a_window_no_screen_could_show_is_refused() {
    let project = tempfile::tempdir().unwrap();
    let written = "format_version = 1\n[project]\nname = \"X\"\nmain_scene = \"main.scene\"\n[desktop]\nwidth = 3\n";
    std::fs::write(project.path().join("sindri.toml"), written).unwrap();
    let scene = std::fs::read(repository("examples/one-button/assets/flappy.scene")).unwrap();
    std::fs::write(project.path().join("main.scene"), scene).unwrap();
    let error = ProjectExport::gather(project.path()).unwrap_err();
    assert!(error.to_string().contains("width is 3"), "{error}");
}
