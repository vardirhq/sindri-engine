# Dusk Road, the platformer fixture

A frozen copy of
[Dusk Road](https://github.com/sindri-games/platformer/tree/ab63ecc)'s
manifest and assets (and the browser goal observer, `browser_goal.decay`),
taken when the game moved to its own repository. That repository now holds
[Tinderfoot](https://github.com/sindri-games/platformer), a different game that
replaced it, so this is the only level of Dusk Road still played.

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

Change it only for the engine check that needs the change. It follows no
game, and nothing here should be kept in step with one.
