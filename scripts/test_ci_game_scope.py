"""The fast path must never classify shared or ambiguous changes as one game."""
import unittest
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile

from scripts.ci_game_scope import classify, docs_only


class ScopeTests(unittest.TestCase):
    def test_each_game_and_changelog(self):
        for path, game, package in [
            ('games/weave-poc/assets/main.scene', 'weave-poc', 'weave-poc'),
        ]:
            with self.subTest(game=game):
                self.assertEqual(classify([path, 'CHANGELOG.md']), (game, package))

    def test_shared_and_ambiguous_always_full(self):
        for paths in [[], ['CHANGELOG.md'], ['games/weave-poc/assets/x', 'games/shapes-lab/assets/x'],
                      ['games/weave-poc/assets/x', 'crates/sindri-render/src/lib.rs'],
                      ['games/weave-poc/Cargo.toml'], ['games/weave-poc/build.rs'],
                      ['games/weave-poc/assets/x', 'docs/parity.md'], ['games/unknown/assets/x'],
                      ['games/shapes-lab/assets/x'], ['games/voxel-lab/src/lib.rs'],
                      ['fixtures/lamplighter/assets/world.scene'],
                      ['fixtures/platformer/assets/level-1.scene'],
                      ['fixtures/causeway/assets/causeway.scene'], ['tools/level.py']]:
            with self.subTest(paths=paths):
                self.assertIsNone(classify(paths))

    def test_documentation_and_website(self):
        for paths in [['docs/parity.md'], ['CHANGELOG.md'], ['docs/capabilities/physics.toml'],
                      ['site/directory.json', 'site/build_play.py', 'site/screenshots/a.jpg'],
                      ['README.md', 'AGENTS.md', 'fixtures/platformer/README.md']]:
            with self.subTest(paths=paths):
                self.assertTrue(docs_only(paths))

    def test_anything_else_with_documentation_is_full(self):
        for path in ['crates/sindri-render/src/lib.rs', 'docs/generated/decay-api.md',
                     'decay/LANGUAGE.md', 'scripts/capture-games.sh', 'Cargo.toml',
                     '.github/workflows/ci.yml', 'examples/ui/assets/main.scene',
                     'fixtures/platformer/assets/level-1.scene', 'docs.rs', 'sites/a.md']:
            with self.subTest(path=path):
                self.assertFalse(docs_only([path]))
                self.assertFalse(docs_only(['docs/parity.md', path]))
        self.assertFalse(docs_only([]))

    def test_documents_compiled_into_rust_are_tested_by_the_docs_job(self):
        root = Path(__file__).resolve().parent.parent
        workflow = (root / '.github/workflows/ci.yml').read_text(encoding='utf-8')
        job = re.search(r'(?ms)^  docs_tests:$.*?(?=^  \S)', workflow).group()
        sources = subprocess.run(['git', 'ls-files', '-z', '*.rs'], cwd=root, check=True,
                                 capture_output=True, text=True).stdout.split('\0')
        found = 0
        for source in filter(None, sources):
            text = (root / source).read_text(encoding='utf-8')
            for name in re.findall(r'include_(?:str|bytes)!\(\s*"([^"]+)"', text):
                target = os.path.normpath(os.path.join(os.path.dirname(source), name))
                if not docs_only([target]):
                    continue
                found += 1
                package = re.split(r'/(?:src|tests|benches|examples)/', source)[0].rsplit('/', 1)[-1]
                # The whole package's tests, or the one test that reads it.
                runs = [line for line in job.splitlines() if f'--package {package} ' in line]
                stem = Path(source).stem if '/tests/' in source else None
                with self.subTest(source=source, document=target):
                    self.assertTrue(any('--test ' not in line or line.endswith(f'--test {stem}')
                                        for line in runs))
        self.assertGreater(found, 0)

    def test_rename_across_boundaries_is_full(self):
        self.assertIsNone(classify(['games/weave-poc/assets/a', 'games/voxel-lab/assets/b']))

    def test_git_diff_rename_and_failed_base_are_conservative(self):
        script = Path(__file__).with_name('ci_game_scope.py').resolve()
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            subprocess.run(['git', 'init', '-q'], cwd=root, check=True)
            subprocess.run(['git', 'config', 'user.email', 'ci@example.invalid'], cwd=root, check=True)
            subprocess.run(['git', 'config', 'user.name', 'CI test'], cwd=root, check=True)
            old = root / 'games/weave-poc/assets/old.scene'
            old.parent.mkdir(parents=True)
            old.write_text('scene')
            subprocess.run(['git', 'add', '.'], cwd=root, check=True)
            subprocess.run(['git', 'commit', '-qm', 'base'], cwd=root, check=True)
            new = root / 'games/shapes-lab/assets/new.scene'
            new.parent.mkdir(parents=True)
            old.rename(new)
            subprocess.run(['git', 'add', '-A'], cwd=root, check=True)
            subprocess.run(['git', 'commit', '-qm', 'move'], cwd=root, check=True)
            env = dict(os.environ)
            env.pop('GITHUB_OUTPUT', None)
            for base in ('HEAD^', 'missing-ref'):
                result = subprocess.run([sys.executable, str(script), base], cwd=root, env=env,
                                        check=True, capture_output=True, text=True)
                self.assertIn('light=false', result.stdout)
                self.assertIn('docs=false', result.stdout)


if __name__ == '__main__':
    unittest.main()
