#!/usr/bin/env python3
"""Builds the player a game's Android app carries, for each processor.

    python3 scripts/build-android-player.py --out players/android

Needs Android's NDK, found through ANDROID_NDK_HOME or as the newest one in
ANDROID_HOME, and the Rust targets:

    rustup target add aarch64-linux-android x86_64-linux-android

The libraries land where `sindri project export --target android` looks for
them: `<out>/arm64-v8a/` for phones and `<out>/x86_64/` for the emulator."""

import argparse
import os
import pathlib
import platform
import shutil
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
LIBRARY = "libsindri_player_android.so"
PROCESSORS = {"arm64-v8a": "aarch64-linux-android", "x86_64": "x86_64-linux-android"}
# The oldest Android a game runs on, as the app's manifest says too
# (crates/sindri-export/src/android/mod.rs).
OLDEST = 26


def tools():
    """The NDK's compilers for this computer."""
    named = os.environ.get("ANDROID_NDK_HOME") or os.environ.get("ANDROID_NDK_ROOT")
    if named:
        found = pathlib.Path(named)
    else:
        sdk = os.environ.get("ANDROID_HOME") or os.environ.get("ANDROID_SDK_ROOT")
        kept = pathlib.Path(sdk) / "ndk" if sdk else None
        if not kept or not kept.is_dir():
            sys.exit("no NDK: install one and set ANDROID_NDK_HOME to its folder")
        found = max(kept.iterdir(), key=lambda ndk: [int(n) for n in ndk.name.split(".") if n.isdigit()])
    # One folder, named for the computer it runs on; a Mac's says x86_64 on any.
    host = {"Linux": "linux", "Darwin": "darwin", "Windows": "windows"}[platform.system()]
    folder = found / "toolchains" / "llvm" / "prebuilt" / f"{host}-x86_64" / "bin"
    if not folder.is_dir():
        sys.exit(f"{folder} is not there: ANDROID_NDK_HOME has to be an NDK's folder")
    return folder


def build(target, folder, lint):
    script = ".cmd" if platform.system() == "Windows" else ""
    program = ".exe" if platform.system() == "Windows" else ""
    compiler = folder / f"{target}{OLDEST}-clang{script}"
    under, shouted = target.replace("-", "_"), target.replace("-", "_").upper()
    env = dict(os.environ)
    env[f"CARGO_TARGET_{shouted}_LINKER"] = str(compiler)
    env[f"CC_{under}"] = str(compiler)
    env[f"CXX_{under}"] = str(folder / f"{target}{OLDEST}-clang++{script}")
    env[f"AR_{under}"] = str(folder / f"llvm-ar{program}")
    # A library has to start on a page of memory, 16 KB on new phones.
    env[f"CARGO_TARGET_{shouted}_RUSTFLAGS"] = "-Clink-arg=-Wl,-z,max-page-size=16384 -Cstrip=symbols"
    # The player's own code for a phone is compiled nowhere else, so it is
    # linted with the same tools it is built with.
    ours = ["sindri-player-android", "sindri-player", "sindri-desktop", "sindri-gpu"]
    if lint:
        named = [part for package in ours for part in ("-p", package)]
        subprocess.run(
            ["cargo", "clippy", "--release", "--lib", *named, "--target", target, "--", "-D", "warnings"],
            cwd=ROOT,
            env=env,
            check=True,
        )
    subprocess.run(
        ["cargo", "build", "--release", "-p", ours[0], "--target", target],
        cwd=ROOT,
        env=env,
        check=True,
    )
    built = pathlib.Path(env.get("CARGO_TARGET_DIR", ROOT / "target"))
    return built / target / "release" / LIBRARY


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--out", type=pathlib.Path, required=True)
    parser.add_argument("--only", choices=PROCESSORS, action="append", help="just this processor")
    parser.add_argument("--lint", action="store_true", help="run clippy on it first")
    args = parser.parse_args()
    folder = tools()
    for processor in args.only or PROCESSORS:
        library = build(PROCESSORS[processor], folder, args.lint)
        to = args.out / processor / LIBRARY
        to.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(library, to)
        print(f"{to} ({to.stat().st_size / 1e6:.1f} MB)")


if __name__ == "__main__":
    main()
