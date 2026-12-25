#!/usr/bin/env python3
"""Select a safe narrow PR scope: one game, or documentation and the website.

Unknown or shared changes run in full.
"""
import os
import subprocess
import sys

# Only games with their own Rust test package and project export are scoped.
GAMES = {
    'weave-poc': ('games/weave-poc/', 'weave-poc'),
}


def classify(paths):
    """Return (game, package), or None if this is not one game alone."""
    found = set()
    for path in paths:
        if path == 'CHANGELOG.md':
            continue
        match = next((game for game, (prefix, _) in GAMES.items() if path.startswith(prefix)), None)
        if match is None:
            return None
        # Cargo manifests affect dependency resolution and cache safety. Build
        # scripts can affect compilation outside the game; both require full CI.
        if path.rsplit('/', 1)[-1] in {'Cargo.toml', 'Cargo.lock', 'build.rs'}:
            return None
        found.add(match)
    if len(found) != 1:
        return None
    game = found.pop()
    return game, GAMES[game][1]


def docs_only(paths):
    """Whether every path is prose or the website, which no engine check reads.

    `docs/generated/` is compiled into the editor and the `sindri` command, so
    it runs in full. The documents that tests compile in are covered by the
    tests CI's docs job runs; `test_ci_game_scope.py` holds the two together.
    """
    def prose(path):
        if path.startswith('docs/generated/'):
            return False
        return (path.startswith(('docs/', 'site/'))
                or path.rsplit('/', 1)[-1] == 'README.md'
                or ('/' not in path and path.endswith('.md')))
    return bool(paths) and all(prose(path) for path in paths)


def main():
    if len(sys.argv) != 2:
        raise SystemExit('usage: ci_game_scope.py BASE')
    try:
        result = subprocess.run(
            ['git', 'diff', '--name-only', '--no-renames', '-z', sys.argv[1], 'HEAD'],
            check=True, stdout=subprocess.PIPE,
        )
        paths = [os.fsdecode(path) for path in result.stdout.split(b'\0') if path]
        selected, docs = classify(paths), docs_only(paths)
    except (OSError, subprocess.CalledProcessError):
        selected, docs = None, False
    game, package = selected if selected else ('', '')
    values = f'light={str(bool(selected)).lower()}\ngame={game}\npackage={package}\ndocs={str(docs).lower()}\n'
    print(values, end='')
    if output := os.environ.get('GITHUB_OUTPUT'):
        with open(output, 'a', encoding='utf-8') as out:
            out.write(values)


if __name__ == '__main__':
    main()
