# Orbital fixture

A frozen copy of [Orbital: Last Stand](https://github.com/sindri-games/orbital)'s
manifest and assets, taken when the game moved to its own repository. It is
not the game: change the game there.

It stays because the engine's own tests lean on a real, dense project with
prefabs spawned from Decay, screens switched on by script, several scenes and
Weave stylesheets:

- `editor/tests/orbital_project.rs` opens it the way the editor does and asks
  what arrived;
- `editor/tests/scrub_a_run.rs` and `crates/sindri-runtime/tests/a_run_goes_back.rs`
  record a run, rewind it and check it plays the same again;
- `editor/src/project/scene_board.rs` reads its two scenes and the doors
  between them;
- `crates/sindri-export/tests/weave_assets.rs` gathers its Weave import graph;
- `tools/isometric-baker/web/build.mjs` bundles its detonation recipe as the
  baker's sample.

Change it only for the engine test that needs the change. It does not follow
the game, and nothing here should be kept in step with it.
