# Platformer fixture

A frozen copy of [Dusk Road](https://github.com/sindri-games/platformer)'s
manifest and assets (and the browser goal observer, `browser_goal.decay`),
taken when the game moved to its own repository. It is not the game: change
the game there.

It stays because the engine's own checks lean on a real 2D level:

- CI's batch benchmark and the editor's `--benchmark` run open its first level
  (`scripts/browser/prepare-platformer.py`, `scripts/check-platformer-batches.py`);
- the browser goal smoke plays that level to the flag from the keyboard;
- `editor/tests/play_matches_the_build.rs`, `editor/tests/scene_joint_saves.rs`
  and the run-edit tests open it in the editor;
- `crates/sindri-export/tests/physics_materials.rs`,
  `crates/sindri-cli/tests/debug_views.rs` and `project-capture`'s own test
  check its physics profiles and debug views;
- `sindri-chiptune` re-renders its committed `.sindrisfx` sounds.

Change it only for the engine check that needs the change. It does not follow
the game, and nothing here should be kept in step with it.
