#!/usr/bin/env python3
"""Print a hash of everything a crate's browser build compiles from.

The hash covers every in-repository crate the crate reaches through path
dependencies (normal, build and target-specific, not dev), the workspace
manifests those crates inherit from, files they `include_bytes!` or
`include_str!` from outside their own folder, `Cargo.lock`, the toolchain and
the cargo config, and the `--salt` text (the build tool and its flags).

Two commits with the same hash produce the same `wasm-pack` output, so a build
cached under it can be reused. File contents come from git's index, so run it
in a clean checkout, as CI is.

    python3 scripts/wasm_cache_key.py crates/sindri-player --salt "wasm-pack 0.13.1"
"""

import argparse
import hashlib
import re
import subprocess
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
ALWAYS = ["Cargo.lock", "Cargo.toml", "rust-toolchain.toml", ".cargo/config.toml"]
INCLUDE = re.compile(r'include_(?:bytes|str)!\s*\(\s*"([^"]+)"')


def manifest(directory):
    return tomllib.loads((directory / "Cargo.toml").read_text())


def workspace_root(directory):
    """The nearest folder at or above a crate whose manifest declares a workspace."""
    for folder in (directory, *directory.parents):
        path = folder / "Cargo.toml"
        if path.is_file() and "workspace" in tomllib.loads(path.read_text()):
            return folder
        if folder == ROOT:
            break
    return None


def path_dependencies(directory):
    """Folders of the crates this crate depends on by path, workspace ones included."""
    data = manifest(directory)
    tables = [data.get("dependencies", {}), data.get("build-dependencies", {})]
    for target in data.get("target", {}).values():
        tables += [target.get("dependencies", {}), target.get("build-dependencies", {})]
    root = workspace_root(directory)
    inherited = manifest(root).get("workspace", {}).get("dependencies", {}) if root else {}
    for table in tables:
        for name, spec in table.items():
            base = directory
            if isinstance(spec, dict) and spec.get("workspace"):
                spec, base = inherited.get(name, {}), root
            if isinstance(spec, dict) and "path" in spec:
                yield (base / spec["path"]).resolve()


def tracked(paths):
    if not paths:
        return []
    result = subprocess.run(["git", "ls-files", "-z", "--", *paths], cwd=ROOT,
                            check=True, stdout=subprocess.PIPE)
    return [name for name in result.stdout.decode().split("\0") if name]


def inputs(crate):
    """Every repository path the crate's build reads, relative to the root."""
    start = (ROOT / crate).resolve()
    crates, queue = set(), [start]
    while queue:
        directory = queue.pop()
        if directory in crates:
            continue
        if not (directory / "Cargo.toml").is_file():
            raise SystemExit(f"no Cargo.toml in {directory}")
        crates.add(directory)
        queue.extend(path_dependencies(directory))
    paths = set(ALWAYS)
    for directory in crates:
        if not directory.is_relative_to(ROOT):
            raise SystemExit(f"{directory} is outside the repository")
        paths.add(directory.relative_to(ROOT).as_posix())
        root = workspace_root(directory)
        if root:
            paths.add((root / "Cargo.toml").relative_to(ROOT).as_posix())
        # A file included from outside the crate's folder is an input too.
        for name in tracked([directory.relative_to(ROOT).as_posix()]):
            if not name.endswith(".rs"):
                continue
            source = ROOT / name
            for target in INCLUDE.findall(source.read_text(errors="replace")):
                found = (source.parent / target).resolve()
                if not found.is_relative_to(directory) and found.is_relative_to(ROOT):
                    paths.add(found.relative_to(ROOT).as_posix())
    return sorted(paths)


def key(crate, salt=""):
    paths = [p for p in inputs(crate) if (ROOT / p).exists()]
    listing = subprocess.run(["git", "ls-files", "-s", "-z", "--", *paths], cwd=ROOT,
                             check=True, stdout=subprocess.PIPE).stdout
    digest = hashlib.sha256(salt.encode() + b"\0" + listing)
    return digest.hexdigest()[:32]


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("crate", help="the crate's folder, relative to the repository root")
    parser.add_argument("--salt", default="", help="build tool and flags, so changing them misses")
    parser.add_argument("--list", action="store_true", help="print the input paths instead")
    args = parser.parse_args()
    print("\n".join(inputs(args.crate)) if args.list else key(args.crate, args.salt))
