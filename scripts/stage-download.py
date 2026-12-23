#!/usr/bin/env python3
"""Puts a Sindri download together: one folder that is unzipped and run.

    python3 scripts/stage-download.py --programs target/release --players players \\
        --target x86_64-unknown-linux-gnu --out dist/Sindri

`players` holds a folder for each system a game can be packaged for, `windows`,
`linux`, `web` and `android`, as `sindri project export` looks for them beside itself. Any
missing file fails the run: a download without its Windows player would only be
noticed by whoever exports for Windows."""

import argparse
import pathlib
import shutil
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
PROGRAMS = {"sindri-editor": "sindri-editor", "sindri": "sindri-cli", "decay-lsp": "decay-lsp"}
PLAYERS = {
    "windows": ("sindri-player", "x86_64-pc-windows-msvc", ("sindri-player.exe",)),
    "linux": ("sindri-player", "x86_64-unknown-linux-gnu", ("sindri-player",)),
    "web": ("sindri-player", "wasm32-unknown-unknown", ("sindri_player.js", "sindri_player_bg.wasm")),
    "android": (
        "sindri-player-android",
        "aarch64-linux-android",
        tuple(f"{processor}/libsindri_player_android.so" for processor in ("arm64-v8a", "x86_64")),
    ),
}
NOTICES = "THIRD-PARTY-NOTICES.txt"
README = """Sindri {version}

An early preview: expect things to change between versions.

  sindri-editor   the editor; open one of the folders in examples/ to start
  sindri          the same from a terminal: sindri --help
  decay-lsp       checks Decay scripts, for editors and for `decay-lsp --check .`
  players/        what File > Export game... and `sindri project export` put in
                  a game for Windows, Linux, the web and Android

The programs are not signed. Windows may say it protected your PC: choose
More info, then Run anyway.

Guides: https://github.com/vardirhq/sindri-engine/tree/main/docs
Licences: LICENSE-MIT or LICENSE-APACHE, and {notices}.
"""


def copy(source, to):
    if not source.is_file():
        sys.exit(f"{source} is missing")
    to.parent.mkdir(parents=True, exist_ok=True)
    shutil.copy2(source, to)


def notices(packages, target, out):
    script = ROOT / "scripts" / "third-party-notices.py"
    subprocess.run([sys.executable, script, *packages, "--target", target, "--out", out], check=True)


def version():
    manifest = (ROOT / "Cargo.toml").read_text(encoding="utf-8")
    return manifest.split("[workspace.package]")[1].split('version = "')[1].split('"')[0]


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--programs", type=pathlib.Path, required=True, help="where cargo built them")
    parser.add_argument("--players", type=pathlib.Path, required=True)
    parser.add_argument("--target", required=True, help="the Rust target the programs are for")
    parser.add_argument("--vsix", type=pathlib.Path, help="the VS Code extension, to install from the editor")
    parser.add_argument("--out", type=pathlib.Path, required=True, help="a folder that does not exist yet")
    args = parser.parse_args()
    if args.out.exists():
        sys.exit(f"{args.out} is already there")
    ending = ".exe" if "windows" in args.target else ""
    for program in PROGRAMS:
        copy(args.programs / f"{program}{ending}", args.out / f"{program}{ending}")
    for system, (package, target, files) in PLAYERS.items():
        folder = args.out / "players" / system
        for name in files:
            copy(args.players / system / name, folder / name)
        notices([package], target, folder / NOTICES)
    if args.vsix:
        copy(args.vsix, args.out / "sindri-decay.vsix")
    for name in ("LICENSE-MIT", "LICENSE-APACHE"):
        copy(ROOT / name, args.out / name)
    notices(PROGRAMS.values(), args.target, args.out / NOTICES)
    # What git tracks, so a build folder in an example is not carried along.
    tracked = subprocess.run(["git", "ls-files", "-z", "examples"], cwd=ROOT, check=True, capture_output=True)
    for name in tracked.stdout.decode().split("\0"):
        if name:
            copy(ROOT / name, args.out / name)
    (args.out / "README.txt").write_text(README.format(version=version(), notices=NOTICES), encoding="utf-8")
    size = sum(path.stat().st_size for path in args.out.rglob("*") if path.is_file())
    print(f"{args.out}: {size // 1_000_000} MB")


if __name__ == "__main__":
    main()
