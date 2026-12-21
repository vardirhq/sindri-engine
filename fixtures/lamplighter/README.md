# Lamplighter fixture

A frozen copy of [Lamplighter](https://github.com/sindri-games/lamplighter)'s
manifest and assets, taken when the game moved to its own repository. It is
not the game: change the game there.

It stays because the engine's own tests lean on a real, dense project:

- Sindri Mobile bundles it as the sample project the app opens
  (`mobile/android/app/build.gradle.kts`), and `mobile/native/tests` opens,
  edits, saves and plays its scenes;
- `crates/sindri-cli/tests/the_command.rs` checks and plays it;
- the visual Decay tests in `crates/sindri-authoring` read its scripts;
- `editor/tests/mobile_first_slice.rs` round-trips it through the editor;
- `mobile/prototype/index.html` shows its textures.

Change it only for the engine test that needs the change. It does not follow
the game, and nothing here should be kept in step with it.
