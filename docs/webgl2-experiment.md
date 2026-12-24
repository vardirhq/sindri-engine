# WebGL2 experiment

**An experiment, not a supported target.** No export ships it and no page
loads it. `AGENTS.md` and the roadmap still defer a WebGL2 fallback; this
records what one would take, so that can be decided on evidence.

## Why

Chrome gives WebGPU to no Samsung Xclipse GPU, which is every Exynos Galaxy. A
Galaxy S26 (Xclipse 960, Android 17, Chrome 159) gets no adapter, and none for
WebGPU Compatibility Mode either, but WebGL2 works there with float render
targets. `/gpu-check/` reports the same for any device.

## Building it

```bash
wasm-pack build crates/sindri-player --target web --out-dir pkg-webgl -- --features webgl
```

The player asks for a WebGPU adapter first and draws with WebGL2 only without
one. The exported page still stops a browser with no adapter before the player
loads, so trying this needs that check in `page.html` taken out.

## What was found

Played in Chromium with WebGPU withheld, beside native captures: the UI
example, 3D Lighting Lab, Model Animation Lab, the Causeway fixture, and a copy
of Lighting Lab with a sky, `hdr`, bloom, soft shadows, occlusion and
antialiasing. They look the same by eye, apart from the occlusion. Physics,
tween, sprite shaders, day and night, Shapes Lab and the Lamplighter, Platformer
and Orbital fixtures also run without a GPU error, not compared to a capture.

2D needed no change to the renderer. 3D needed:

| WebGL2 has no | So |
|---|---|
| second format for a texture | an imported model's picture is uploaded twice, as color and as data |
| storage buffers | joints go in a uniform buffer, at most 256 a skin |
| shader reads of multisampled or depth textures | no 4x multisampling and no screen-space occlusion; edges are still smoothed |
| views of one array layer | each level of a sky's blur is made in its own texture and copied in |
| `reverseBits` | spelled out in the shader |

The last two apply on every backend; the rest only where the device is OpenGL
(`crates/sindri-render/src/downlevel.rs`).

The player grows from 5.0 to 6.1 MB, gzipped and without `wasm-opt -O`.

## Not known yet

- Frame rate on a real phone. Everything above ran on a software renderer.
- Voxel worlds, depth of field, night vision, project shaders beyond the ones
  in those projects, and a lost graphics context.
- Lamplighter once stopped with `line height cannot be 0`, in a run whose model
  textures had already been refused. It has not come back since they were fixed.

## What supporting it would take

1. A second player build in the downloads, and a page that loads it only when
   there is no WebGPU adapter, so nobody else pays for its size.
2. Browser smoke runs with WebGPU withheld, so a new shader cannot break it.
3. `AGENTS.md`, the roadmap and `docs/parity.md` changed to say so.
