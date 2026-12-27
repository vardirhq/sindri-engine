# A runtime without a GPU

**Status: step 1 of 5 is done;** the runtime no longer compiles `rodio` or
`gilrs`, and still compiles `wgpu`. Scoped on 2026-12-27 by making the change in
a throwaway worktree and compiling it. The numbers below come from that trial.

`sindri-runtime` is one run of a scene. It opens no window and touches no
device, but it compiles crates that do:

```text
sindri-runtime  -> sindri-scene    -> sindri-render -> wgpu, glyphon
sindri-runtime  -> sindri-platform -> rodio (ALSA), gilrs (libudev)   # gone
```

So a build that only steps a game, checks a script or answers an editor's
question compiles a graphics stack, and until step 1 also needed
`libasound2-dev` and `libudev-dev` installed on Linux. It is also the first
thing any port to a platform `wgpu` does not reach would run into.

| Crate | Crates compiled at first | After step 1 | After all of it |
| --- | ---: | ---: | ---: |
| `sindri-runtime` | 222 | 195 | 138 |
| `sindri-authoring` | 223 | 196 | 139 |
| `sindri-decay` | 149 | 149 | 87 |
| `decay-lsp` | 150 | 150 | 88 |

`sindri-cli` does not shrink: it plays and captures, so it wants a GPU.

## The shape: a feature, not a new crate

`sindri-render` gains a `gpu` feature, on by default, that turns on `wgpu` and
`glyphon`. Without it the crate is the frame's data: cameras, lights, sprites,
shapes, text instances, model and mesh data, the frame plan and its culling.
`sindri-scene` asks for it without defaults, and hosts that draw keep the
default.

This works because an extracted frame already holds no GPU resource.
`RenderModel` and `RenderMesh` are checked vertices and indices, and the
renderer uploads from them on its own side.

A separate data crate would enforce the same boundary, but Rust does not allow
inherent methods on another crate's types. Every `SpriteInstance::layout()` and
`SpriteDepth::compare()` would become a free function, and everything the
renderer reads through `pub(crate)` would have to be public. The feature needs
neither, and `sindri-platform` already does the same with `audio` and `gamepad`.
If a second renderer ever needs the data alone, the feature marks where to cut.

## What stands in the way

Five things are more than a `#[cfg]`:

1. **`ModelImage` names `wgpu`'s sampler types.** It needs its own wrap and
   filter enums, converted where the renderer uploads. This is the one public
   break: `crates/sindri/src/model.rs` and `sindri-gpu`'s imported-model tests
   build these values.
2. **`TextureRegistry::MISSING` is a handle on a GPU type.** It belongs on
   `TextureId`. Keep the old name as an alias.
3. **`measure_ui_text` takes a `TextRenderer`.** It needs only `measure`, so it
   takes a small `MeasureText` trait the renderer implements. A host without a
   GPU passes its own or measures nothing, as it can today.
4. **Sprite shaders are checked through `wgpu::naga`.** `sindri-render` depends
   on `naga` directly, on native targets only, so `sindri project check` keeps
   refusing a broken shader. The version has to move with `wgpu`'s. Two copies
   of `naga` in the tree means it did not.
5. **`WorldSettings` and `RASTER_EM` sit in renderer modules.** They move out.

The rest is gating. The trial touched 37 files, 306 lines added and 114 removed,
with 138 `cfg` attributes across 18 files of `sindri-render`. That many
attributes is a sign to split the mixed files (`mesh`, `sprite_batch`, `shape`,
`shadow`, `bloom`, `texture`) into a data half and a GPU half, so that one
attribute on a `mod` line does the work. Do the split as part of the change.

## Order of work

Each step is a pull request that leaves `main` working.

1. **Platform features — done.** `sindri-runtime` takes `sindri-platform` without
   defaults. Sindri Mobile already asked for this and did not get it, because the
   runtime turned both features back on for every crate that used it. Hosts that
   play sound or read pads ask for the defaults themselves.
2. **The five changes above**, with `wgpu` still required. No behaviour changes.
3. **Split the mixed files** in `sindri-render`, still without a feature.
4. **Add the `gpu` feature** and turn it off in `sindri-scene`. Its
   `text_sizing` test measures with the real renderer, so `sindri-render` with
   its defaults becomes a dev-dependency there.
5. **Hold it in CI**, and correct the note on `sindri-runtime` in `AGENTS.md`.

Steps 2 to 4 pay off together.

## Holding it

Cargo merges features across a build, so `cargo check --workspace` always turns
`gpu` on and proves nothing. CI has to look at the crate by itself:

```sh
cargo check -p sindri-runtime
! cargo tree -p sindri-runtime -e normal --prefix none | grep -E '^(wgpu|glyphon|rodio|gilrs|winit) '
```

It is done when that passes, the workspace's tests and the browser smoke tests
pass unchanged, and a sprite shader that does not compile is still refused by
`sindri project check` with its line.

## What the trial showed

- `sindri-scene`, `sindri-decay`, `sindri-runtime` and `sindri-authoring` compile
  with no `wgpu`, `glyphon`, `rodio` or `gilrs` in their trees.
- With the feature on, the player, capture, the CLI, the editor, Voxel Lab and
  Sindri Mobile compile (on Linux), and all 922 tests of `sindri-scene` and
  `sindri-render` pass.
- Not tried: the browser build, the Android target, Clippy, and drawing a frame
  on a real device. The trial's own code was thrown away, so treat it as proof
  that the plan holds rather than as work already done.

## Not part of this

- **Shaders compiled ahead of time.** `sindri-render` hands WGSL to `wgpu` when
  it runs, a project's own sprite shaders included. A platform that forbids that
  needs a shader step in export. It is separate work and nothing needs it yet.
- **Any console port.** See *Console targets* in [parity](parity.md). This work
  removes one obstacle and is justified without it.
