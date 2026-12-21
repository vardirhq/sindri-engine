# Causeway fixture

A frozen copy of [Causeway](https://github.com/sindri-games/causeway)'s
manifest and assets, taken when the game moved to its own repository. It is
not the game: change the game there.

It stays because the engine's own checks lean on a lit 3D project of imported
models, Weave screens and music:

- `crates/sindri-export/tests/exports_a_project.rs` exports it, and CI exports
  it for the browser smoke and the startup failure-path checks;
- `editor/tests/companion_project.rs` opens it in the editor, and CI's editor
  capture opens `assets/tile-volume-editor.scene`;
- the HTML import tests, the HTML benchmark and the text renderer's tests load
  its fonts from `assets/fonts`.

Change it only for the engine check that needs the change. It does not follow
the game, and nothing here should be kept in step with it.
