# Games without WebGPU

A web export draws with WebGPU. Where a browser has none to offer, it plays the
same game with WebGL2.

Chrome holds WebGPU back from some phones whatever their graphics chip can do:
every Exynos Galaxy with an Xclipse GPU, for one, up to the Galaxy S26. Their
WebGL2 works. `/gpu-check/` on the site says what any device has.

## How a page chooses

The page asks for a WebGPU adapter. With one it loads `pkg/`, and nothing here
applies. Without one, and with a WebGL2 that can draw floating point pictures,
it loads `pkg/webgl/`, a second build of the same player:

```bash
wasm-pack build crates/sindri-player --target web --out-dir pkg
wasm-pack build crates/sindri-player --target web --out-dir pkg/webgl -- --features webgl
```

It is separate because it is about a fifth larger (6.1 MB against 5.0, gzipped,
before `wasm-opt`): it carries a shader translator. Only a browser that needs it
downloads it. An export without that folder plays as before with WebGPU, and
tells anyone else that their browser cannot run it.

A site with many games can keep one copy: `sindri-export --webgl <folder>` says
where it is, relative to `--base`. Sindri's own site does.

## What is different

A game needs no change, and looks the same but for this:

- No screen-space occlusion (`ambient_occlusion.screen_space`). Baked occlusion
  stays.
- No 4x multisampling in an `hdr` world. `post_process.antialias` still smooths
  edges.
- At most 256 joints in one skinned model. More is an error when it is drawn.
- A project's own sprite shaders are translated to GLSL ES 3.00, so one that
  uses storage buffers or `reverseBits` fails here only.

A browser may take a WebGL2 page's graphics back, usually for want of memory.
The page then says so and offers to start again.

## In the renderer

`crates/sindri-render/src/downlevel.rs` answers what an OpenGL device cannot do,
asked of the device rather than of the build.

| WebGL2 has no | So |
|---|---|
| second format for a texture | an imported model's picture is uploaded twice, as color and as data |
| storage buffers | joints go in a uniform buffer |
| shader reads of multisampled or depth textures | multisampling and screen-space occlusion are off |
| views of one array layer | each level of a sky's blur is made in its own texture and copied in |
| `reverseBits` | spelled out in the shader |

wgpu also takes an array of six layers for a cube and of one for a plain
texture, so the sky's array has seven.

A new shader or buffer can break WebGL2 and nothing else. CI plays Causeway,
Lamplighter, a voxel world, a lit `hdr` world with a sky, an animated model,
sprite shaders, the UI example and the physics example with WebGPU withheld. The same by hand:

```bash
SINDRI_WEBGL2=1 SINDRI_BASE_PATH=/ node scripts/browser/smoke.mjs dist shot.png
```

## Not covered

- Voxel Lab, the cube and triangle examples and the site's tools have pages of
  their own and still need WebGPU.
- WebGPU Compatibility Mode. wgpu does not offer it yet
  ([gfx-rs/wgpu#8124](https://github.com/gfx-rs/wgpu/issues/8124)), and the phone
  that led here refuses it too.
