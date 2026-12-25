<!-- Generated from docs/capabilities/rendering.toml by `cargo run -p sindri-capabilities -- --write`. Edit the source, not this file. -->

# Hosts and rendering

How a game reaches a window or a browser, how the GPU is negotiated, and what
the renderer can actually draw: sprites, shapes, text, 2D lighting, tilemaps
and tile volumes, 3D meshes and models, and the world presentation stack.
`docs/rendering-frame-pipeline.md`, `docs/rendering-surface.md` and
`docs/rendering-color.md` are the contracts.

Each entry links its tests and the projects that exercise it. Surface marks match the row in [parity](../parity.md) where one is named: ✅ works and is exercised · 🟡 a useful slice, with the gap named · ❌ absent · — not applicable.

| Capability | Engine | Editor | Decay | Proof |
| --- | :-: | :-: | :-: | :-: |
| **Hosts and GPU** | | | | |
| [Native desktop](#hosts) | ✅ | ✅ | — | ✅ |
| [Browser / WASM](#browser) | ✅ | — | — | ✅ |
| [GPU negotiation and swapchain policy](#gpu-negotiation) | ✅ | — | — | ✅ |
| **Frame and scene extraction** | | | | |
| [Extraction, preparation and ordered passes](#frame-pipeline) | ✅ | ✅ | — | ✅ |
| [Cameras, depth, cube primitive, inline textured surface mesh](#cameras-and-capture) | 🟡 | 🟡 | ❌ | 🟡 |
| **Sprites and shapes** | | | | |
| [Sprites, sheets, UVs, layers, blending](#sprites) | ✅ | ✅ | 🟡 | ✅ |
| [Advanced sprite colour transform](#sprite-colour-transform) | ✅ | ✅ | ✅ | ✅ |
| [Procedural shapes](#procedural-shapes) | ✅ | 🟡 | ✅ | ✅ |
| [Custom shaders / materials](#sprite-shaders) | 🟡 | ✅ | ✅ | 🟡 |
| [Sprite masking / stencil](#sprite-masks) | ✅ | ✅ | ✅ | ✅ |
| [Nine-slice sprites](#nine-slice) | ✅ | ✅ | ✅ | ✅ |
| **3D models** | | | | |
| [Skeletal animation](#skeletal-animation) | 🟡 | ✅ | ✅ | 🟡 |
| [Imported 3D model instancing](#imported-model-instancing) | 🟡 | — | — | 🟡 |
| [glTF / model import](#glb-models) | 🟡 | ❌ | ❌ | ✅ |
| **Sprite animation** | | | | |
| [Sprite frame clips, timing, loop state](#sprite-animation) | ✅ | ✅ | ✅ | ✅ |
| [Clip authoring and preview](#sheet-slicer) | — | ✅ | — | ✅ |
| **Text** | | | | |
| [World-space text](#world-text) | ✅ | ✅ | ✅ | ✅ |
| [Rich text](#rich-text) | ✅ | ✅ | ✅ | ✅ |
| **2D lighting** | | | | |
| [2D lights and shadows](#lights-2d) | ✅ | 🟡 | ✅ | ✅ |
| [Normal map studio](#normal-map-studio) | ✅ | ✅ | — | ✅ |
| **Tilemaps and tile volumes** | | | | |
| [Tilemaps (ortho + iso, overhang)](#tilemaps) | ✅ | ✅ | ✅ | ✅ |
| [Autotiling / rule tiles](#autotiling) | ✅ | 🟡 | ✅ | ✅ |
| [Stackable tile volumes](#tile-volumes) | ✅ | 🟡 | 🟡 | ❌ |
| [Navigation over tile volume surfaces](#tile-volume-navigation) | ✅ | — | ✅ | ❌ |
| **World presentation** | | | | |
| [Camera follow / confine / shake](#camera-view-bounds) | ✅ | 🟡 | 🟡 | ✅ |
| [3D directional + ambient lighting](#environment-lighting) | 🟡 | 🟡 | 🟡 | 🟡 |
| [Sky and reflections](#surroundings) | 🟡 | 🟡 | ❌ | 🟡 |
| [Voxel ambient occlusion / contact depth](#voxel-ao) | 🟡 | 🟡 | ❌ | 🟡 |
| [Post-processing stack](#post-processing) | 🟡 | 🟡 | ✅ | ✅ |
| [Authored fog/AO/post stack in shipped project hosts](#project-host-fog-post) | ✅ | — | ✅ | ✅ |
| **3D** | | | | |
| [3D view culling](#view-culling-3d) | 🟡 | — | — | ✅ |
| **Not yet** | | | | |
| [Font fallback and richer spans](#font-fallback) | ❌ | ❌ | — | — |
| [Tile volume terrain tools](#tile-volume-terrain) | ❌ | ❌ | — | — |
| **3D foundation** | | | | |
| [3D orbit / third-person camera](#orbit-camera-3d) | 🟡 | 🟡 | 🟡 | 🟡 |
| [Shared standard material factors](#standard-material-factors) | 🟡 | 🟡 | ❌ | 🟡 |
| [Authored textured geometry normals](#textured-geometry-normals) | 🟡 | ❌ | ❌ | 🟡 |
| [Lighting](#shared-lighting-integration) | 🟡 | 🟡 | 🟡 | 🟡 |
| [3D point and spot lights](#local-lights-3d) | 🟡 | 🟡 | 🟡 | 🟡 |
| [Runtime ambient and background controls](#runtime-environment) | 🟡 | 🟡 | 🟡 | 🟡 |
| [Scripted day/night cycle](#daynight-cycle) | 🟡 | 🟡 | 🟡 | 🟡 |
| [Retained inline mesh geometry](#retained-inline-meshes) | 🟡 | 🟡 | — | 🟡 |
| [Authored material sidedness](#material-sidedness) | 🟡 | 🟡 | — | 🟡 |
| [Shared render material profiles](#render-material-profiles) | 🟡 | 🟡 | — | 🟡 |
| **3D rendering** | | | | |
| [Imported-model occlusion silhouettes](#model-occlusion-silhouettes) | ✅ | ❌ | — | ✅ |

## Hosts and GPU

<a id="hosts"></a>

### Native desktop

One `Game` loop runs windowed on desktop, in a browser and headless, with failures reaching the host whole.

Engine ✅ · Editor ✅ · Decay — · Proof ✅ — parity row *Native desktop*

**Tested by:** [`crates/sindri-desktop/src/host/app.rs`](../../crates/sindri-desktop/src/host/app.rs), [`crates/sindri-platform/tests/game_loop.rs`](../../crates/sindri-platform/tests/game_loop.rs)

**Exercised in:** [`sindri-games/platformer`](https://github.com/sindri-games/platformer), [`sindri-games/orbital`](https://github.com/sindri-games/orbital)

**See:** [`docs/platform-host.md`](../../docs/platform-host.md)

<details markdown="1">
<summary>Evidence</summary>

`Game` receives `start`, `fixed_update`, `update`, and `stop`, each with a
`FrameContext` carrying the world, the input state, and frame time, and each
able to fail in a way that reaches the host rather than being swallowed. The
same loop runs windowed on a desktop, in a browser through the same `winit`
event loop and canvas attachment, and headless in a test.

`DesktopApp` supplies the window, event loop, and input translation once, so
an application does not rewrite them. Target-specific code is confined to the
crates that must have it. Application failures retain their complete
`std::error::Error` source chain when logged natively or announced through the
browser's `sindri:failed` event, rather than exposing only the outer host
error.

</details>

<a id="browser"></a>

### Browser / WASM

The engine runs in a browser over WebGPU, or WebGL2 where WebGPU is withheld, with the same pictures and the same Decay behavior as native.

Engine ✅ · Editor — · Decay — · Proof ✅ — parity row *Browser / WASM*

**Tested by:** [`scripts/browser/smoke.mjs`](../../scripts/browser/smoke.mjs), [`crates/sindri-export/tests/exports_a_project.rs`](../../crates/sindri-export/tests/exports_a_project.rs)

**Exercised in:** [`examples/cube`](../../examples/cube), [`sindri-games/platformer`](https://github.com/sindri-games/platformer)

**See:** [`docs/browser.md`](../../docs/browser.md), [`docs/webgl2.md`](../../docs/webgl2.md)

<details markdown="1">
<summary>Evidence</summary>

The cube example draws the same picture in Chromium as it does natively, in
the same colours, over WebGPU, and games are playable there with Decay
executing on the browser target. `scripts/browser/smoke.mjs` checks that a page
starts the engine and fails when it does not.

A browser with no WebGPU adapter, as Chrome is on some phones, downloads a
second player that draws with WebGL2, without screen-space occlusion, 4x
multisampling or skins of more than 256 joints. CI plays 2D, imported 3D,
`hdr`, voxel and UI projects with WebGPU withheld.

</details>

<a id="gpu-negotiation"></a>

### GPU negotiation and swapchain policy

Shared adapter/device negotiation with conservative limits, one policy for every swapchain outcome, and enforced sRGB.

Engine ✅ · Editor — · Decay — · Proof ✅

**Tested by:** [`crates/sindri-gpu/src/surface/tests.rs`](../../crates/sindri-gpu/src/surface/tests.rs)

**Exercised in:** [`examples/triangle`](../../examples/triangle), [`examples/cube`](../../examples/cube)

**See:** [`docs/rendering-surface.md`](../../docs/rendering-surface.md)

<details markdown="1">
<summary>Evidence</summary>

Adapter, device, and queue negotiation is shared, with conservative
cross-target limits, resource labels, and errors that name what failed.
Swapchain acquisition has seven outcomes and one policy applied to all of
them, so hosts do not re-derive when to skip, reconfigure, or recreate.
Surfaces must negotiate an sRGB format or fail loudly. Headless adapter
initialisation is proven in CI on software Vulkan.

</details>

## Frame and scene extraction

<a id="frame-pipeline"></a>

### Extraction, preparation and ordered passes

Frames are extracted from the world, validated and ordered deterministically by stage, layer and insertion.

Engine ✅ · Editor ✅ · Decay — · Proof ✅

**Tested by:** [`crates/sindri-render/src/frame.rs`](../../crates/sindri-render/src/frame.rs), [`crates/sindri-scene/tests/extraction/passes.rs`](../../crates/sindri-scene/tests/extraction/passes.rs), [`crates/sindri-scene/tests/extraction/textures.rs`](../../crates/sindri-scene/tests/extraction/textures.rs), [`crates/sindri-scene/tests/extraction/assets.rs`](../../crates/sindri-scene/tests/extraction/assets.rs)

**Exercised in:** [`sindri-games/platformer`](https://github.com/sindri-games/platformer)

**See:** [`docs/rendering-frame-pipeline.md`](../../docs/rendering-frame-pipeline.md), [`docs/scene-extraction.md`](../../docs/scene-extraction.md)

<details markdown="1">
<summary>Evidence</summary>

A frame goes through extraction, preparation, and rendering. Preparation
validates and orders passes deterministically by stage, then layer, then
insertion order; stage order is `Opaque3d`, `Transparent2d`, `Overlay`.

Gameplay writes to the world and nothing tells the renderer. `SceneExtractor`
derives an ordered frame from whatever the world currently holds, using the
built-in camera, mesh, sprite, tilemap, animation, and text schemas. No scene
needs hand-written extraction code.

Textures bind by reference: a scene names `textures/badge.png`, the renderer
knows only a `TextureId`, and one place knows both. An unbound reference draws
a magenta checker and is reported by name rather than failing the frame or
silently reusing the last texture.

</details>

<a id="cameras-and-capture"></a>

### Cameras, depth, cube primitive, inline textured surface mesh

Perspective and orthographic cameras with tested projection maths, depth, and deterministic offscreen PNG capture.

Engine 🟡 · Editor 🟡 · Decay ❌ · Proof 🟡 — parity row *Cameras, depth, cube primitive, inline textured surface mesh*

**Tested by:** [`crates/sindri-render/src/camera.rs`](../../crates/sindri-render/src/camera.rs), [`crates/sindri-render/src/offscreen.rs`](../../crates/sindri-render/src/offscreen.rs), [`crates/sindri-scene/tests/extraction/cameras.rs`](../../crates/sindri-scene/tests/extraction/cameras.rs)

**Exercised in:** [`examples/cube`](../../examples/cube)

**See:** [`docs/cameras.md`](../../docs/cameras.md), [`docs/rendering-color.md`](../../docs/rendering-color.md)

<details markdown="1">
<summary>Evidence</summary>

What can be drawn includes a triangle, a coloured cube, and a textured cube
with depth testing. The frame clears once before anything draws, so a scene of
only sprites has a depth buffer to test against. Perspective and orthographic
cameras exist with tested projection maths, and the zero-to-one depth range and
Y-up convention are chosen in one place rather than at each call site. Colour
space is enforced by a shared constant, and the offscreen capture verifies
authored colours actually survive to the pixels. Offscreen rendering produces a
deterministic PNG, which CI uploads.

</details>

## Sprites and shapes

<a id="sprites"></a>

### Sprites, sheets, UVs, layers, blending

Textured sprites in screen or world space, batched per space, layer and texture, cut by named sheet parts.

Engine ✅ · Editor ✅ · Decay 🟡 · Proof ✅ — parity row *Sprites, sheets, UVs, layers, blending*

**Tested by:** [`crates/sindri-gpu/tests/sprite_batches_are_independent.rs`](../../crates/sindri-gpu/tests/sprite_batches_are_independent.rs), [`crates/sindri-gpu/tests/sprite_uv_rect.rs`](../../crates/sindri-gpu/tests/sprite_uv_rect.rs), [`crates/sindri-gpu/tests/world_sprites.rs`](../../crates/sindri-gpu/tests/world_sprites.rs), [`crates/sindri-gpu/tests/sprite_textures_follow_their_registry.rs`](../../crates/sindri-gpu/tests/sprite_textures_follow_their_registry.rs), [`crates/sindri-render/src/sprite_batch/tests.rs`](../../crates/sindri-render/src/sprite_batch/tests.rs), [`crates/sindri-scene/tests/extraction/sprites.rs`](../../crates/sindri-scene/tests/extraction/sprites.rs), [`crates/sindri-scene/src/picking/tests.rs`](../../crates/sindri-scene/src/picking/tests.rs), [`crates/sindri-core/src/sheet/tests.rs`](../../crates/sindri-core/src/sheet/tests.rs)

**Exercised in:** [`sindri-games/platformer`](https://github.com/sindri-games/platformer), [`sindri-games/orbital`](https://github.com/sindri-games/orbital), [`sindri-games/lamplighter`](https://github.com/sindri-games/lamplighter)

<details markdown="1">
<summary>Evidence</summary>

Textured sprites carry tint, anchor, and layer. A sprite is either
screen-anchored, which is the default and cannot be occluded by the world, or
in the world, drawn through the world camera by its full transform and hidden
by opaque geometry in front of it. Sprites batch per space, layer, and texture,
with a measured five-to-one draw-call reduction. Each batch draws with its own
camera and its own instances, from buffers of its own; a GPU test draws two
batches at two scales into one frame and reads back the pixels that only come
out right when they stayed separate.

**A sliced image says how it is cut, once.** A sheet document beside a
texture — `textures/tiles.png` is sliced by `textures/tiles.sheet`, at a
derived ID nothing has to declare — names the parts of it, either as a grid or
as explicit rects. A scene then writes `textures/tiles.png#floor`, and the `#`
that had always been rejected inside an asset ID is what carries the name,
because it was reserved so a fragment could not leak into a path. Names rather
than indices, so a re-slice that moves a cell does not silently change what a
scene draws. Rects are checked once, where a sheet binds, and ride on the
instance so every part of one sheet stays in one draw call — a GPU test reads
the pixels back to prove the shader honours it. A name no loaded sheet places
draws the whole image and is reported by `unresolved_sprites`, the same rule an
unbound texture follows.

**A sprite is placed on its object.** Its own `size` and `offset` put the
picture in the object's space before the object's scale, so a body's art is
sized without scaling its collider and needs no object of its own. Extraction,
picking and selection boxes apply the same placement; a test places a turned,
scaled body's art and picks a sprite whose picture sits beside its origin.
Lamplighter's Wick carries his art this way.

</details>

<a id="sprite-colour-transform"></a>

### Advanced sprite colour transform

Per-instance RGBA multipliers and offsets, `sample * tint * multiply + offset`, without breaking batches.

Engine ✅ · Editor ✅ · Decay ✅ · Proof ✅ — parity row *Advanced sprite colour transform*

**Tested by:** [`crates/sindri-scene/tests/extraction/sprites.rs`](../../crates/sindri-scene/tests/extraction/sprites.rs)

**Exercised in:** [`sindri-games/orbital`](https://github.com/sindri-games/orbital)

**See:** [`docs/color-transform-design.md`](../../docs/color-transform-design.md)

<details markdown="1">
<summary>Evidence</summary>

A sprite may carry independent RGBA multipliers and offsets evaluated as
`sample * tint * multiply + offset`, travelling per instance so two sprites
recoloured differently still share a draw call. The identity is
`multiply = [1, 1, 1, 1]` and `offset = [0, 0, 0, 0]`, so a sprite authored
before the transform existed draws exactly as it did. A transform that is not
finite is refused at extraction rather than drawn — the reachable case is
narrowing, since `1e39` is an ordinary `f64` and an infinity once it is an
`f32` — while a finite value outside zero to one is left alone for the render
target to clip. The editor draws the two quadruples as labelled RGBA rows inside
an advanced section, collapsed until the scene has authored one and resettable
to the identity. Orbital's mine blast flashes white-hot through the colour
offset, which a tint cannot do, and cools within a few frames.

</details>

<a id="procedural-shapes"></a>

### Procedural shapes

Rectangles, ellipses, grids, regular polygons and up-to-eight-point hulls evaluated crisply in the shape shader.

Engine ✅ · Editor 🟡 · Decay ✅ · Proof ✅ — parity row *Procedural shapes*

**Tested by:** [`crates/sindri-render/src/shape/mod.rs`](../../crates/sindri-render/src/shape/mod.rs), [`crates/sindri-decay/tests/a_script_authors_shape.rs`](../../crates/sindri-decay/tests/a_script_authors_shape.rs), [`sindri-games/orbital/tests/every_boss_is_its_own.rs`](https://github.com/sindri-games/orbital/blob/main/tests/every_boss_is_its_own.rs)

**Exercised in:** [`sindri-games/orbital`](https://github.com/sindri-games/orbital)

<details markdown="1">
<summary>Evidence</summary>

Rectangles, ellipses, grids, and regular polygons are evaluated in the shape
shader. A polygon may also carry up to eight explicit 2D vertices; those points
travel in the same instanced payload and the shader measures against the
actual authored edges, so an irregular hull remains crisp without becoming a
texture. When no points are authored, regular polygons keep their existing
path. The eight-point cap keeps the per-instance vertex attributes inside
Sindri's conservative WebGPU limits. Orbital Last Stand exercises the
capability with the Strider's exact six-point hull.

</details>

<a id="sprite-shaders"></a>

### Custom shaders / materials

A sprite can be drawn through a project `.wgsl` function, validated with naga by every host and hot-reloaded in the editor.

Engine 🟡 · Editor ✅ · Decay ✅ · Proof 🟡 — parity row *Custom shaders / materials*

**Tested by:** [`crates/sindri-render/src/sprite_shader/tests.rs`](../../crates/sindri-render/src/sprite_shader/tests.rs), [`crates/sindri-gpu/tests/sprite_shaders.rs`](../../crates/sindri-gpu/tests/sprite_shaders.rs), [`crates/sindri-scene/tests/extraction/sprite_shaders.rs`](../../crates/sindri-scene/tests/extraction/sprite_shaders.rs), [`crates/sindri-capture/tests/the_sprite_shader_demo_works.rs`](../../crates/sindri-capture/tests/the_sprite_shader_demo_works.rs)

**Exercised in:** [`examples/sprite-shaders`](../../examples/sprite-shaders)

**See:** [`docs/sprite-shaders.md`](../../docs/sprite-shaders.md)

**Limits:**

- Shaders reach `sindri.sprite` only, with one texture and no material asset.

<details markdown="1">
<summary>Evidence</summary>

`sindri.sprite` names a `.wgsl` asset in `shader` and carries four
`shader_params`. The file defines
`fn sprite_shader(input: SpriteShaderInput) -> vec4<f32>`, handed the pixel as
it would draw unshaded, its UVs and the sprite's UV rect, its world position,
the four parameters and the scene's clock, with `sample_sprite` and
`sprite_texel_size` to read the texture again; the engine supplies the vertex
stage and pipeline around it. Parameters ride on the instance, so sprites
sharing a texture and a shader share a draw. Every host validates a shader with
naga as it binds it: the editor loads, watches and hot-reloads the ones a scene
names, `sindri-player` reads them natively and from the export manifest, and
`sindri-export` refuses one that does not compile. A failure names the file and
the line in the project's own numbering and the sprite falls back to the
built-in look. Decay writes `this.sprite.shader_params.{x,y,z,w}`.
`examples/sprite-shaders` draws an outline, a dissolve, a hit flash and a wave.

</details>

<a id="sprite-masks"></a>

### Sprite masking / stencil

`sindri.sprite_mask` lets sprites draw only inside or outside a soft alpha shape, without a stencil or broken batches.

Engine ✅ · Editor ✅ · Decay ✅ · Proof ✅ — parity row *Sprite masking / stencil*

**Tested by:** [`crates/sindri-gpu/tests/sprite_masks.rs`](../../crates/sindri-gpu/tests/sprite_masks.rs), [`crates/sindri-scene/tests/extraction/sprite_masks.rs`](../../crates/sindri-scene/tests/extraction/sprite_masks.rs), [`crates/sindri-capture/tests/the_sprite_mask_demo_works.rs`](../../crates/sindri-capture/tests/the_sprite_mask_demo_works.rs)

**Exercised in:** [`examples/sprite-masks`](../../examples/sprite-masks)

**See:** [`docs/sprite-masks.md`](../../docs/sprite-masks.md)

**Limits:**

- World sprites only.

<details markdown="1">
<summary>Evidence</summary>

`sindri.sprite_mask` places a picture whose alpha is a shape, and a sprite with
`mask: inside` or `outside` and the mask's name draws only within or beyond it,
softly where the mask is soft. The mask is batch state read in the fragment
stage, so masked sprites still share draws and nothing needs a stencil.
`examples/sprite-masks` reveals a meadow and a hidden gem through a wandering
keyhole.

</details>

<a id="nine-slice"></a>

### Nine-slice sprites

A `sliced` sprite or UI image keeps its sheet-recorded border and stretches only the middle, in one draw.

Engine ✅ · Editor ✅ · Decay ✅ · Proof ✅ — parity row *Nine-slice sprites*

**Tested by:** [`crates/sindri-scene/tests/extraction/nine_slice.rs`](../../crates/sindri-scene/tests/extraction/nine_slice.rs), [`sindri-games/platformer/tests/sliced_panels.rs`](https://github.com/sindri-games/platformer/blob/main/tests/sliced_panels.rs)

**Exercised in:** [`sindri-games/platformer`](https://github.com/sindri-games/platformer)

**See:** [`docs/nine-slice.md`](../../docs/nine-slice.md)

<details markdown="1">
<summary>Evidence</summary>

A sprite or UI image drawn `sliced` keeps the border its sheet records, in
pixels by sprite name, and stretches only the middle: nine quads in the image's
own space, sharing one draw. `border_scale` sets how big a border pixel is
drawn. The sheet slicer drags the border's guides on the image. The
platformer's HUD frame and signboard are one 24-pixel panel.

</details>

## 3D models

<a id="skeletal-animation"></a>

### Skeletal animation

Rigged GLB models play and cross-fade their clips, chosen by the scene or a script.

Engine 🟡 · Editor ✅ · Decay ✅ · Proof 🟡 — parity row *Skeletal animation*

**Tested by:** [`crates/sindri-assets/src/decode/model/rigged_tests.rs`](../../crates/sindri-assets/src/decode/model/rigged_tests.rs), [`crates/sindri-render/src/model/rig_tests.rs`](../../crates/sindri-render/src/model/rig_tests.rs), [`crates/sindri-gpu/tests/imported_models/skinning.rs`](../../crates/sindri-gpu/tests/imported_models/skinning.rs), [`crates/sindri-scene/src/model_animation/tests.rs`](../../crates/sindri-scene/src/model_animation/tests.rs), [`crates/sindri-scene/tests/extraction/model_animation.rs`](../../crates/sindri-scene/tests/extraction/model_animation.rs), [`crates/sindri-runtime/tests/model_animation_steps.rs`](../../crates/sindri-runtime/tests/model_animation_steps.rs), [`crates/sindri-runtime/tests/a_model_animation_project_plays.rs`](../../crates/sindri-runtime/tests/a_model_animation_project_plays.rs), [`editor/src/native/model_preview.rs`](../../editor/src/native/model_preview.rs), [`editor/src/native/inspector_panel/section/model_animation.rs`](../../editor/src/native/inspector_panel/section/model_animation.rs)

**Exercised in:** [`examples/model-animation`](../../examples/model-animation)

**See:** [`docs/imported-models.md`](../../docs/imported-models.md)

**Limits:**

- A feature example uses it; no game does yet.
- No blend trees, masked clips, clip events, root motion or morph targets.
- Up to four joints move a vertex; cubic spline curves are left out with a warning.

<details markdown="1">
<summary>Evidence</summary>

`sindri.animation.model` beside `sindri.model` names the clip that plays, its
speed, how long a change of clip takes and which clips play once.
`Animation.play`, `fade_to`, `stop`, `restart`, `is_finished`, `time`, `clip`
and `set_speed` drive it from a script. Joints move the mesh on the GPU, in
color and shadow alike, and culling uses the box around the pose.

</details>

<a id="imported-model-instancing"></a>

### Imported 3D model instancing

Compatible imported model draws share GPU submissions in both color and shadow passes.

Engine 🟡 · Editor — · Decay — · Proof 🟡 — parity row *Imported 3D model instancing*

**Tested by:** [`crates/sindri-gpu/tests/imported_models/casting.rs`](../../crates/sindri-gpu/tests/imported_models/casting.rs)

**See:** [`docs/rendering-frame-pipeline.md`](../../docs/rendering-frame-pipeline.md)

**Limits:**

- Initial scope is opaque and visible imported models. Blended silhouettes and other mesh commands do not instance.

<details markdown="1">
<summary>Evidence</summary>

The prepared-frame encoder groups the same imported resource and compatible
material and face visibility state within one opaque run. Each instance keeps
its own model and normal transforms and facing sign. Culling remains per
object. Native GPU regression compares color and shadow pixels and physical
draw counts with the same models split by render layer.

</details>

<a id="glb-models"></a>

### glTF / model import

Self-contained binary GLB decodes to reusable geometry, hierarchy, materials and textures, and draws natively and in the browser.

Engine 🟡 · Editor ❌ · Decay ❌ · Proof ✅ — parity row *glTF / model import*

**Tested by:** [`sindri-games/causeway/tests/the_game_holds_together.rs`](https://github.com/sindri-games/causeway/blob/main/tests/the_game_holds_together.rs), [`crates/sindri-assets/src/decode/model/tests.rs`](../../crates/sindri-assets/src/decode/model/tests.rs), [`crates/sindri-render/src/model/tests.rs`](../../crates/sindri-render/src/model/tests.rs), [`crates/sindri-gpu/tests/imported_models.rs`](../../crates/sindri-gpu/tests/imported_models.rs), [`crates/sindri-gpu/tests/imported_models/maps.rs`](../../crates/sindri-gpu/tests/imported_models/maps.rs), [`sindri-games/drift/tests/culling.rs`](https://github.com/sindri-games/drift/blob/main/tests/culling.rs), [`crates/sindri-scene/tests/extraction/models.rs`](../../crates/sindri-scene/tests/extraction/models.rs), [`crates/sindri-export/tests/imported_models.rs`](../../crates/sindri-export/tests/imported_models.rs), [`crates/sindri/tests/imported_model.rs`](../../crates/sindri/tests/imported_model.rs)

**Exercised in:** [`sindri-games/causeway`](https://github.com/sindri-games/causeway), [`examples/model-collision`](../../examples/model-collision), [`sindri-games/drift`](https://github.com/sindri-games/drift)

**See:** [`docs/imported-models.md`](../../docs/imported-models.md)

**Limits:**

- Full model authoring remains deferred.
- Causeway draws only static, generated models; no flagship imports artist-authored animated GLB yet.

<details markdown="1">
<summary>Evidence</summary>

`ModelAssetDecoder` parses self-contained binary GLB into reusable CPU geometry,
node local matrices/children, materials and embedded base-color, normal and
metallic/roughness textures. The tiny deterministic fixture exercises both
index widths, multiple primitives,
mesh reuse, non-indexed triangles and malformed/unsupported diagnostics.
`AssetLoader` reuse is covered. A separate renderer resource and GPU path retain
normal/UV geometry, hierarchy, textures and materials, composing node and entity
matrices with inverse-transpose normals. GPU readback coverage checks colors,
depth and upload reuse. Readback also checks UV-aligned normal maps and linear
roughness/metalness sampling against equivalent numeric factors. Renderer
resource tests check malformed data. Scene `ModelComponent` references validate
asset paths and extract shared resources
with entity world transforms. Disabled models are discovered without drawing;
missing bindings name the asset. The public facade converts decoded models
without cross-coupling foundational crates. The editor catalogue assigns the
registered component an existing icon/family. Render and static-collision asset
fields now declare model metadata, use a GLB-only project picker and complete
Add Component with an actual model. Independent widget/component history scopes
keep the two selections separate; native review verifies Undo/Redo, save/reopen
and Play with an alternate wall. Broader model authoring remains deferred. Model manifests and export retain original GLB bytes and discover
scene/prefab
references, including inactive entities. Native project capture and the WebGPU
project host prepare/bind models once through the existing asset queue and
apply scene lighting. The exact Low Tide cutaway crawler was visually inspected
in both runtimes at 1200 × 1000, correctly oriented and visibly recognizable.
Exported bytes match the source hash. Full editor authoring,
animation and skinning remain deferred. This external proof does not claim
the repository's in-tree game completion surface. Model Collision Lab now also
has native player-window visual proof on X11/software Vulkan, after editor asset
selection and save/reopen; the imported wall blocks keyboard movement and the
walker renders on the goal pad.
Causeway draws every island, figure and building as a generated GLB with
emissive materials, lit by the sun and point lights.
DRIFT exercises mapped materials through all eight shuttle block GLBs.
Textures carry mipmaps by their glTF filter, averaged as light for color, with
cutout coverage kept and 8x anisotropy; a GPU readback draws one-texel checks
small and expects their average (`crates/sindri-gpu/tests/imported_models/mips.rs`).
See [imported models](../imported-models.md).

</details>

## Sprite animation

<a id="sprite-animation"></a>

### Sprite frame clips, timing, loop state

Clips of named sheet parts, played as runtime state and chosen by scripts without dirtying the scene.

Engine ✅ · Editor ✅ · Decay ✅ · Proof ✅ — parity row *Sprite frame clips, timing, loop state*

**Tested by:** [`crates/sindri-scene/src/animation/tests.rs`](../../crates/sindri-scene/src/animation/tests.rs), [`crates/sindri-scene/tests/extraction/animation.rs`](../../crates/sindri-scene/tests/extraction/animation.rs), [`crates/sindri-decay/tests/a_script_plays_a_clip.rs`](../../crates/sindri-decay/tests/a_script_plays_a_clip.rs), [`sindri-games/low-tide/tests/a_crawler_looks_alive.rs`](https://github.com/sindri-games/low-tide/blob/main/tests/a_crawler_looks_alive.rs)

**Exercised in:** [`sindri-games/low-tide`](https://github.com/sindri-games/low-tide), [`sindri-games/platformer`](https://github.com/sindri-games/platformer)

<details markdown="1">
<summary>Evidence</summary>

`sindri.animation.sprite` holds clips of sprite names and which one plays,
`SpriteAnimations` holds where each sprite has got to, and the cursor holds a
name rather than a rect so playback does not depend on where anything sits in
an image. Playback is runtime state, so watching an animation run does not
rewrite the scene it came from.

`Animation.play`, `stop` and `restart` name one of the clips the scene
authored; `is_finished`, `frame` and `clip` read where playback has got to;
`set_speed` scales it. Choosing is authored state and writes the component, so
it lives in the world and undoes and saves like anything else, while the cursor
is derived and is only read — which is what keeps a script driving an
animation from dirtying the scene. `play` is idempotent so that the natural way
to write it (`if moving { play("walk") }`, named on every frame) runs the clip
instead of pinning it to frame one; `restart` is the separate thing to want.

An animated sprite whose reference names no part of its sheet draws the first
frame of the clip it is playing rather than the whole sheet, so a scene shows a
pose before anything has run it — in a game's opening frame, in an offscreen
capture, and in the editor outside play mode. Once a clip is running it decides
alone: a frame that resolves to nothing draws the whole image rather than the
resting pose, because a plausible picture of the wrong moment is the failure
that hides.

Low Tide exercises speed-controlled clips on children of a moving deck: its two
tread belts roll with actual movement, pivot in opposite directions, hold their
frame while flooded and resume after the ebb.

</details>

<a id="sheet-slicer"></a>

### Clip authoring and preview

The Sprite sheet tab slices an image on the canvas, names cells, and the animation inspector builds and previews clips.

Engine — · Editor ✅ · Decay — · Proof ✅ — parity row *Clip authoring and preview*

**Tested by:** [`editor/src/slicer/tests.rs`](../../editor/src/slicer/tests.rs)

**Exercised in:** [`sindri-games/platformer`](https://github.com/sindri-games/platformer)

<details markdown="1">
<summary>Evidence</summary>

Selecting a texture opens it in the Sprite sheet tab, a top-row tab beside the
Scene and Game views, where the image fills the canvas pixel-sharp on a
checkerboard, zooms about the pointer with the wheel (5% to 6400%), pans with
the middle or right button, and fits back with Fit. Each cell is outlined on
the picture, named cells are labelled once there is room, and with nothing open
the tab lists every image in the project. The slice itself is the inspector's
while an image is open: columns, rows, margin and spacing are drags, so a
packed sheet with gutters can be cut and not only one that divides edge to
edge. A cell is named by clicking it, and the panel lists the cells that have
names rather than a field per cell, so a 16x16 atlas is as workable as a
four-frame strip. Saving writes the sidecar, and the browser then lists the
sprites underneath the image, collapsed until asked for. A sprite's animation
inspector creates, renames, and removes clips from those named cells, orders
frames, edits timing and looping, chooses the runtime clip, and previews it
without changing scene state.

</details>

## Text

<a id="world-text"></a>

### World-space text

`sindri.text` places a label in world units over the sprites of its layer.

Engine ✅ · Editor ✅ · Decay ✅ · Proof ✅ — parity row *World-space text*

**Tested by:** [`crates/sindri-scene/tests/extraction/world_text.rs`](../../crates/sindri-scene/tests/extraction/world_text.rs), [`crates/sindri-render/tests/text_measurement.rs`](../../crates/sindri-render/tests/text_measurement.rs), [`sindri-games/orbital/tests/damage_numbers.rs`](https://github.com/sindri-games/orbital/blob/main/tests/damage_numbers.rs)

**Exercised in:** [`sindri-games/orbital`](https://github.com/sindri-games/orbital)

**See:** [`docs/world-text.md`](../../docs/world-text.md)

<details markdown="1">
<summary>Evidence</summary>

`sindri.text` is the UI label's fields in world units, placed at its entity and
drawn over the sprites of its layer. Decay writes the words with `Ui.set_text`
and `Ui.set_number` and reaches `this.world_text.color`. Orbital's landed shots
float their damage.

</details>

<a id="rich-text"></a>

### Rich text

With `rich: true`, `[b]`, `[i]` and `[color=#rrggbb]` tags in UI or world text are spans.

Engine ✅ · Editor ✅ · Decay ✅ · Proof ✅ — parity row *Rich text*

**Tested by:** [`crates/sindri-render/src/text/rich.rs`](../../crates/sindri-render/src/text/rich.rs), [`crates/sindri-scene/tests/extraction/text.rs`](../../crates/sindri-scene/tests/extraction/text.rs)

**Exercised in:** [`sindri-games/orbital`](https://github.com/sindri-games/orbital)

<details markdown="1">
<summary>Evidence</summary>

With `rich: true`, `[b]`, `[i]` and `[color=#rrggbb]` tags in either kind of
text are spans. Orbital's critical hits float their damage in bold gold.

</details>

## 2D lighting

<a id="lights-2d"></a>

### 2D lights and shadows

Ambient plus point lights, normal maps and exact visibility shadows from occluders and tilemaps, for sprites, tiles and maps.

Engine ✅ · Editor 🟡 · Decay ✅ · Proof ✅ — parity row *2D lights and shadows*

**Tested by:** [`crates/sindri-render/src/light2d/tests.rs`](../../crates/sindri-render/src/light2d/tests.rs), [`crates/sindri-gpu/tests/sprite_lights.rs`](../../crates/sindri-gpu/tests/sprite_lights.rs), [`crates/sindri-scene/tests/extraction/lights_2d.rs`](../../crates/sindri-scene/tests/extraction/lights_2d.rs), [`crates/sindri-scene/tests/extraction/shadows_2d.rs`](../../crates/sindri-scene/tests/extraction/shadows_2d.rs), [`crates/sindri-scene/src/components/shadow2d.rs`](../../crates/sindri-scene/src/components/shadow2d.rs), [`crates/sindri-scene/src/light_field.rs`](../../crates/sindri-scene/src/light_field.rs), [`crates/sindri-decay/tests/a_script_asks_the_light.rs`](../../crates/sindri-decay/tests/a_script_asks_the_light.rs), [`sindri-games/platformer/tests/cave_lights.rs`](https://github.com/sindri-games/platformer/blob/main/tests/cave_lights.rs), [`sindri-games/low-tide/tests/the_basin_is_lit.rs`](https://github.com/sindri-games/low-tide/blob/main/tests/the_basin_is_lit.rs)

**Exercised in:** [`sindri-games/platformer`](https://github.com/sindri-games/platformer), [`sindri-games/low-tide`](https://github.com/sindri-games/low-tide)

**See:** [`docs/2d-lights.md`](../../docs/2d-lights.md)

**Limits:**

- A frame carries the 16 lights nearest the camera.
- A source holds 256 angular intervals; past that the narrowest slivers of shadow fold into their neighbors.

<details markdown="1">
<summary>Evidence</summary>

With `lighting_2d` on in `sindri.environment`, world sprites, tilemaps, flecks
and world shapes are multiplied by the light reaching them: an ambient color
plus every `sindri.light2d` point light within its radius, faded by its
falloff. A sprite opts out with `unlit`, additive shapes are light themselves,
and the UI is never lit. A sprite or tilemap may name a `normal_map` laid out
like its texture; a light's `height` then decides how squarely it meets each
texel, so a low light rakes across the relief. A light with `shadows` on is
blocked by `sindri.light2d.occluder` boxes, polygons and the solid cells of a
tilemap: the region it sees is built on the CPU each frame as sorted angular
intervals, each holding the line of the nearest blocking edge, so a shadow ends at
the exact angle of an edge's end and the shader and `Lighting2d::at` run the same
arithmetic. An optional five-sample area light produces approximate soft shadows; Lamplighter uses it for its lanterns.
`sindri.shadow2d` is the other half of a shadow, the one a viewer looks at: a
feathered contact ellipse under a sprite, and its own picture laid on the ground
away from each of the two strongest lights near it, as long as `height * distance /
light height` up to `max_length` and as dark as the light that reaches its feet.
`sindri.sight2d` on one entity makes it the viewer: what it cannot see past an
occluder is dimmed by `unseen`, out to its `radius`. A light with a `cone_angle` below 360 is a spot light: a beam `cone_direction`
degrees round, fading at its edge by `cone_softness`. An `offset` places a light from its entity, turning and scaling with it, and the cast shadows and `Lighting.level` read the same place. Decay writes a light's color,
intensity, radius, falloff, height and beam, and
asks the lighting with `Lighting.visible(from, to)` for line of sight past the
occluders and `Lighting.level(point)` for how bright a place is. The Scene
view draws light radii and occluder outlines with handles. The platformer's
cave is the proof. A voxel world viewed as a map is lit too, and its
`normal_maps` name a normal map for each texture its squares draw from: Low
Tide's Basin is lit by a sun that follows the tide from noon through a golden
hour to a moonlit flood, and its crawler carries lamps and shadow-casting
headlights.

</details>

<a id="normal-map-studio"></a>

### Normal map studio

The Normal map tab derives a sprite's normal map and previews it under the game's own 2D lighting.

Engine ✅ · Editor ✅ · Decay — · Proof ✅

**Tested by:** [`crates/sindri-assets/src/normal_map/tests.rs`](../../crates/sindri-assets/src/normal_map/tests.rs), [`tools/normal-map-web/src/lib.rs`](../../tools/normal-map-web/src/lib.rs), [`editor/src/normal_studio/tests.rs`](../../editor/src/normal_studio/tests.rs), [`editor/src/native/normal_studio/scene/tests.rs`](../../editor/src/native/normal_studio/scene/tests.rs), [`sindri-games/platformer/tests/studio_normal_map.rs`](https://github.com/sindri-games/platformer/blob/main/tests/studio_normal_map.rs)

**Exercised in:** [`sindri-games/platformer`](https://github.com/sindri-games/platformer)

**See:** [`docs/normal-map-studio.md`](../../docs/normal-map-studio.md)

<details markdown="1">
<summary>Evidence</summary>

The responsive browser studio uses the same generation library and saves PNG
and settings files; its lighting preview is approximate. The editor Normal map
tab derives a sprite's `normal_map` from its brightness or a
painted height map, keeping its size, alpha and pixel edges, with each sheet
cell kept apart, and material presets as starting values. The preview is the
game's own 2D lighting rather than an imitation: the studio's surface, light
and ambient are a `sindri.sprite`, a `sindri.light2d` and a
`sindri.environment` in a world of its own, extracted and drawn as the Scene
view draws, and a test requires the frame to equal the one a scene using the
saved map extracts. It shows the map per channel, splits it against the sprite
lit without a map, and orbits a plane in 3D. Saving writes the map and a
`.normalmap` of the settings, so the map is made again from changed art; the
platformer's hero is lit through one made this way.

</details>

## Tilemaps and tile volumes

<a id="tilemaps"></a>

### Tilemaps (ortho + iso, overhang)

One entity draws a grid of sheet tiles into the same batches as loose sprites, painted in the Scene view.

Engine ✅ · Editor ✅ · Decay ✅ · Proof ✅ — parity row *Tilemaps (ortho + iso, overhang)*

**Tested by:** [`crates/sindri-scene/tests/extraction/tilemap.rs`](../../crates/sindri-scene/tests/extraction/tilemap.rs), [`editor/src/tilemap/tests.rs`](../../editor/src/tilemap/tests.rs)

**Exercised in:** [`sindri-games/platformer`](https://github.com/sindri-games/platformer), [`sindri-games/low-tide`](https://github.com/sindri-games/low-tide)

**Limits:**

- Screen-space tilemaps render and edit as data, but direct painting is limited to world space.

<details markdown="1">
<summary>Evidence</summary>

A tilemap is a grid of tiles drawn from one entity: `sindri.tilemap` carries
the map's grid, a palette of sprite names, and a flat array of cells indexing
that palette, with `null` where the map is empty. Its cells become instances in
the same batches loose sprites use, so a prop sorts among the floor rather than
behind it. Columns and rows lay out orthogonally or isometrically, and placing a
tile and finding the tile under a point are inverses on every cell of both.

Selecting a world-space tilemap shows the slices from its texture's sheet as a
visual palette, lets its grid be resized while preserving the overlap, and
turns primary drag in the Scene view into an undoable paint or erase stroke.
The hovered cell is found by inverting the exact camera matrix used to render
that viewport, so an orthographic or isometric map does not need separate
picking approximations. The ordinary component fields still edit projection,
tile size, tint, render layer, and space.

</details>

<a id="autotiling"></a>

### Autotiling / rule tiles

A sheet declares 16-edge, 47-blob or 16-corner terrains; painting one redraws every tile that depends on the cell or corner.

Engine ✅ · Editor 🟡 · Decay ✅ · Proof ✅ — parity row *Autotiling / rule tiles*

**Tested by:** [`crates/sindri-core/src/terrain.rs`](../../crates/sindri-core/src/terrain.rs), [`crates/sindri-scene/src/terrain_paint_tests.rs`](../../crates/sindri-scene/src/terrain_paint_tests.rs), [`crates/sindri-scene/src/terrain_corners_tests.rs`](../../crates/sindri-scene/src/terrain_corners_tests.rs), [`crates/sindri-decay/tests/a_script_paints_terrain.rs`](../../crates/sindri-decay/tests/a_script_paints_terrain.rs), [`crates/sindri-decay/tests/a_script_paints_corners.rs`](../../crates/sindri-decay/tests/a_script_paints_corners.rs), [`sindri-games/lamplighter/tests/the_ground_is_painted.rs`](https://github.com/sindri-games/lamplighter/blob/main/tests/the_ground_is_painted.rs)

**Exercised in:** [`sindri-games/platformer`](https://github.com/sindri-games/platformer), [`sindri-games/lamplighter`](https://github.com/sindri-games/lamplighter)

**See:** [`docs/terrains.md`](../../docs/terrains.md)

**Limits:**

- Corners terrains are proven only by Lamplighter's one ground terrain; the platformer proves edge and blob terrains.
- The editor brush does not offer a corners terrain.
- No random variants, probabilities or custom rules, and no Tiled map import.

<details markdown="1">
<summary>Evidence</summary>

A sheet can declare terrains: the sixteen `edges` or forty-seven `blob`
sprites a cell draws for each pattern of same-terrain neighbors. The tilemap
brush and `Grid.set_terrain` paint a terrain and redraw every neighbor whose
picture depends on the cell, erasing included. The platformer's level is
painted with its ground terrain.

A `corners` terrain is sixteen sprites chosen by which of a tile's four corners
are the terrain, the layout of a Wang or Tiled corner set. It is painted by
corner: `Grid.set_terrain_corner` sets or clears the corner at a grid line's
crossing and rewrites the up to four tiles that meet there, each reading its
own corners back from the sprite it already shows. This was found by trying to
use the first tileset Pixel Lab generated for Lamplighter, which is laid out
this way. Lamplighter's ground is that tileset: `scripts/ground.decay` lays its
dirt path corner by corner, and a test reads the tiles back.

</details>

<a id="tile-volumes"></a>

### Stackable tile volumes

Sparse `(column, row, level)` cells from a `.tileset`, resolved into only the faces nothing covers, in either projection.

Engine ✅ · Editor 🟡 · Decay 🟡 · Proof ❌ — parity row *Stackable tile volumes*

**Tested by:** [`crates/sindri-core/src/tileset/tests.rs`](../../crates/sindri-core/src/tileset/tests.rs), [`crates/sindri-scene/tests/extraction/tile_volume.rs`](../../crates/sindri-scene/tests/extraction/tile_volume.rs), [`crates/sindri-scene/tests/extraction/baked_volume.rs`](../../crates/sindri-scene/tests/extraction/baked_volume.rs), [`crates/sindri-scene/src/tile_chunk.rs`](../../crates/sindri-scene/src/tile_chunk.rs), [`editor/src/tile_volume/tests.rs`](../../editor/src/tile_volume/tests.rs)

**Limits:**

- No game in the repository uses a tile volume since Causeway moved onto the voxel world.

<details markdown="1">
<summary>Evidence</summary>

`sindri.tile_grid` carries the geometry — columns, rows, cell size,
projection, and the screen step one level costs — and `sindri.tile_volume`
carries sparse cells at integer `(column, row, level)` coordinates naming tiles
in a reusable `.tileset` asset. Empty is absence rather than a reserved ID, so
an empty sky costs nothing to store. A tile says what its faces look like,
whether it hides a neighbour's shared face, whether it is solid, and how much of
its cell it fills; the renderer resolves each occupied cell into only the faces
nothing covers, so a column two blocks taller than its neighbour exposes two
side faces without a cliff case and removing a lower block opens a real hole.

**A tile can be shorter than its cell.** `height` is a fraction of a cell
measured from its floor, defaulting to one. A half is a slab. The value is
logical: it decides what the tile hides and how high something standing on it
stands, and says nothing about the art. Anything taller than one cell is
refused when the asset decodes, because occlusion and occupancy both assume a
cell's contents stay inside it. A neighbour hides a side face only when it is at
least as tall as the face it abuts, and a top face survives a block placed
above it unless the tile fills its cell.

**Both projections are real.** `orthogonal` or `isometric` decides where a cell
sits, which of its faces a view can see, and what "behind" means. One tile set
serves both: faces a projection cannot see are left undrawn. Depth belongs to a
cell's column rather than to each drawn face, so a tower keeps the depth of the
column it stands in.

**Runtime tile volumes have one engine-owned chunk unit.** A chunk is 16×16
columns, addressed with Euclidean coordinates and held sparsely by
`TileChunkStore`; materializing it produces the existing scene component.

**A volume is resolved once, not every frame.** It is resolved into faces once
and replayed, with only the depth each cell sorts at measured again. `World`
gives each entity a revision, bumped whenever anything takes a mutable borrow
of it, and `TextureBindings` and `TileSetBindings` each carry a generation,
handed out process-wide; a volume keeps the ones it was built from, so editing
its cells, moving it, changing its grid, rebinding its tile set and re-cutting
its atlas each show up on the next frame. `baked_volume.rs` is one test per
input: each edits exactly one of them and fails if the volume goes on drawing
what it drew before.

**A script reaches one cell at a time.** `Grid.block(volume, column, row,
level)` answers with the tile a cell holds and `Grid.set_block` writes one,
with the empty string meaning absence in both directions. A write naming a tile
the volume's own tile set does not define is refused at the call.

</details>

<a id="tile-volume-navigation"></a>

### Navigation over tile volume surfaces

A volume's walkable surface becomes grid walls by `max_step`, and `Grid.walkable` asks the same question from a script.

Engine ✅ · Editor — · Decay ✅ · Proof ❌

**Tested by:** [`crates/sindri-scene/tests/navigation/volume.rs`](../../crates/sindri-scene/tests/navigation/volume.rs), [`crates/sindri-decay/tests/a_script_asks_what_is_walkable.rs`](../../crates/sindri-decay/tests/a_script_asks_what_is_walkable.rs), [`crates/sindri-scene/tests/extraction/standing_on_ground.rs`](../../crates/sindri-scene/tests/extraction/standing_on_ground.rs)

**Limits:**

- `Grid.walkable` is about a cell, not an edge, so a script-driven walker does not honour `max_step`.
- Separate climb and drop limits wait on directional edges.

<details markdown="1">
<summary>Evidence</summary>

A volume is three-dimensional and grid navigation is not, so the bridge is a
*surface*: for each column, the height of the ground something walking across
it stands on — the top of its highest solid cell, which is a fraction rather
than a level because a slab's top genuinely sits half a cell lower than a
block's. A column holding nothing solid has no surface at all: it is a hole.
Every edge between two columns is then either a step something can take or one
it cannot, and `sindri-grid` already refuses to cross a blocked edge — so the
volume becomes walls rather than the pathfinder learning about levels.
`sindri.grid.navigation` carries `max_step`, one cell by default.

A grid still carrying `sindri.tilemap` navigates by that flat map alone, so
dropping a volume beside an existing floor never closes ground the game already
walks on. Only `WorldGridNavigation::from_world_with_tile_sets` can answer at
all, because which cells are solid and how tall they are is a question only the
tile set answers.

`Grid.walkable(floor, x, y)` answers whether a walker can stand where a point
falls, from the walkable surface the pathfinder walks, choosing the cell by
`sindri_scene::nearest_cell`, the same rule a walker's own placement reads
from. Off the grid, water, decoration and empty columns all answer the same
way. An authored occupant rests on whatever *supports* it; a walker stands only
on what is *walkable*.

</details>

## World presentation

<a id="camera-view-bounds"></a>

### Camera follow / confine / shake

Orthographic 2D camera confinement keeps the view within level edges and can look ahead in portrait as the target moves.

Engine ✅ · Editor 🟡 · Decay 🟡 · Proof ✅ — parity row *Camera follow / confine / shake*

**Tested by:** [`crates/sindri-scene/src/components/camera_confine.rs`](../../crates/sindri-scene/src/components/camera_confine.rs), [`sindri-games/platformer/tests/the_shell.rs`](https://github.com/sindri-games/platformer/blob/main/tests/the_shell.rs)

**Exercised in:** [`sindri-games/platformer`](https://github.com/sindri-games/platformer)

**See:** [`docs/cameras.md`](../../docs/cameras.md)

**Limits:**

- Viewport confinement assumes an unrotated, unscaled 2D camera and an untransformed scene root; shake can cross the bounds.

<a id="environment-lighting"></a>

### 3D directional + ambient lighting

`sindri.environment` and a directional `sindri.light` shade textured 3D geometry, with one bounded shadow map.

Engine 🟡 · Editor 🟡 · Decay 🟡 · Proof 🟡 — parity row *3D directional + ambient lighting*

**Tested by:** [`crates/sindri-gpu/tests/sunlight_faces.rs`](../../crates/sindri-gpu/tests/sunlight_faces.rs), [`crates/sindri-decay/tests/lights3d.rs`](../../crates/sindri-decay/tests/lights3d.rs)

**Exercised in:** [`games/voxel-lab`](../../games/voxel-lab), [`examples/lighting3d`](../../examples/lighting3d), [`examples/daynight`](../../examples/daynight)

**See:** [`docs/world-presentation-plan.md`](../../docs/world-presentation-plan.md)

**Limits:**

- Environment profiles/volumes, weather, water, full material assets and cascaded shadows remain future slices; authored fog and post effects reach the shared project host.

<details markdown="1">
<summary>Evidence</summary>

`sindri.environment` is authored scene state for background, ambient fill,
directional shadows, voxel contact-depth ambient occlusion, and an ordered
world post stack. The sun is a `sindri.light` entity (kind `directional`) aimed
by its rotation along local -Z and drawn and aimed in the Scene view;
`SceneExtractor::lighting` combines it with the environment's ambient into
renderer-owned `WorldLighting`, tolerating an invalid light in the editor;
textured cubes, authored meshes, and cached voxel meshes share that model in
editor and browser rendering. The default renderer lighting preserves the
previous unlit appearance for scenes without an environment. Voxel Lab is the
acceptance surface. Directional shadows use one bounded depth map with authored
coverage, 256–2048 resolution, and bias controls; both transient world meshes
and persistent voxel meshes cast and receive them.


`this.light` and `Entity.light` expose color, intensity, range, spotlight
half-angles and independent boolean enabled state from the shared typed surface.
Setters validate full candidates before mutation, including f32 narrowing and
cross-field cone bounds; failed writes retain payloads and whole colors are
atomic. Reads honor omitted defaults; Color alpha stays one. The enabled flag
changes illumination without deactivating the entity or stopping its scripts.
`examples/lighting3d` is feature proof for Explorer's planned lighting track:
its checked script animates parented points/spots and the sun, reaches lit/dark
Session goals and exercises cube, inline and imported geometry. Completion,
hover, generated docs and typed batch checks share the same metadata. Native,
real WebGPU and editor Play controls are recorded in `3d-lights.md`. In-tree
game adoption and local shadows remain
open; no new uniform or pass cost is introduced.

</details>

<a id="surroundings"></a>

### Sky and reflections

A sky picture and box-shaped rooms light every 3D surface and are mirrored in it, by roughness.

Engine 🟡 · Editor 🟡 · Decay ❌ · Proof 🟡 — parity row *Sky and reflections*

**Tested by:** [`crates/sindri-gpu/tests/realistic_world.rs`](../../crates/sindri-gpu/tests/realistic_world.rs), [`crates/sindri-scene/tests/extraction/surroundings.rs`](../../crates/sindri-scene/tests/extraction/surroundings.rs)

**See:** [`docs/realistic-light.md`](../../docs/realistic-light.md)

**Limits:**

- Room pictures are made outside the editor and do not change as lights do.
- Up to seven rooms are used in a frame, the nearest to the camera.

<a id="voxel-ao"></a>

### Voxel ambient occlusion / contact depth

Voxel meshes carry deterministic corner AO controlled by the environment's contact-depth strength.

Engine 🟡 · Editor 🟡 · Decay ❌ · Proof 🟡 — parity row *Voxel ambient occlusion / contact depth*

**Tested by:** [`crates/sindri-voxel/src/mesh_tests.rs`](../../crates/sindri-voxel/src/mesh_tests.rs)

**Exercised in:** [`games/voxel-lab`](../../games/voxel-lab)

**Limits:**

- Screen-space occlusion covers other geometry; see the post-processing stack.

<a id="post-processing"></a>

### Post-processing stack

Exposure, tone mapping, contrast, saturation, bloom, vignette, 16-bit light, screen-space occlusion and antialiasing in one ordered world post path; overlay/UI stays crisp.

Engine 🟡 · Editor 🟡 · Decay ✅ · Proof ✅ — parity row *Post-processing stack*

**Tested by:** [`crates/sindri-render/src/bloom/mod.rs`](../../crates/sindri-render/src/bloom/mod.rs), [`crates/sindri-gpu/tests/realistic_world.rs`](../../crates/sindri-gpu/tests/realistic_world.rs)

**Exercised in:** [`games/voxel-lab`](../../games/voxel-lab), [`sindri-games/causeway`](https://github.com/sindri-games/causeway)

**See:** [`docs/realistic-light.md`](../../docs/realistic-light.md)

**Limits:**

- LUT grading and advanced cinematic effects remain future slices.

<a id="project-host-fog-post"></a>

### Authored fog/AO/post stack in shipped project hosts

The shared native/browser player and the offscreen project renderer apply an environment's fog, occlusion, grade and bloom as the editor does

Engine ✅ · Editor — · Decay ✅ · Proof ✅ — parity row *Authored fog/AO/post stack in shipped project hosts*

**Tested by:** [`sindri-games/causeway/tests/the_game_holds_together.rs`](https://github.com/sindri-games/causeway/blob/main/tests/the_game_holds_together.rs), [`crates/sindri-decay/tests/environment.rs`](../../crates/sindri-decay/tests/environment.rs)

**Exercised in:** [`sindri-games/causeway`](https://github.com/sindri-games/causeway)

**See:** [`docs/3d-foundation-review.md`](../../docs/3d-foundation-review.md)

<details markdown="1">
<summary>Evidence</summary>

`SceneExtractor::world_settings` gathers an environment's light, shadows, fog,
occlusion strength and grade into one `WorldSettings`, and
`TexturedCubeRenderer::configure` applies them, so the shared native/browser
player and the offscreen project renderer light a frame as the editor does. A
frame with post-processing goes through `encode_lit_frame` and its bloom.
Causeway ships tone mapping, grade, vignette and bloom on its lanterns and
beacon this way. Decay reaches the same settings while a game runs:
`this.environment.fog`, `.post_process` and `.bloom` read and write each field,
checked as the scene's own values are, and Causeway eases every island's fog,
grade and bloom from one mood to the next, flashing them for lightning.

</details>

## 3D

<a id="view-culling-3d"></a>

### 3D view culling

Cubes and imported models wholly out of the camera's view, and out of the light's shadow view while shadows are on, are not drawn.

Engine 🟡 · Editor — · Decay — · Proof ✅ — parity row *3D view culling*

**Tested by:** [`crates/sindri-scene/tests/extraction/culling.rs`](../../crates/sindri-scene/tests/extraction/culling.rs), [`crates/sindri-gpu/tests/imported_models/casting.rs`](../../crates/sindri-gpu/tests/imported_models/casting.rs), [`sindri-games/drift/tests/culling.rs`](https://github.com/sindri-games/drift/blob/main/tests/culling.rs)

**Exercised in:** [`sindri-games/drift`](https://github.com/sindri-games/drift)

**See:** [`sindri-games/drift/docs/plan.md`](https://github.com/sindri-games/drift/blob/main/docs/plan.md)

**Limits:**

- Frustum culling only: geometry hidden behind walls is still drawn. Surface meshes are not culled.

<details markdown="1">
<summary>Evidence</summary>

At extraction, each cube mesh (the unit box) and each imported model (its
model-space box, computed once from every vertex in its node placement) is
placed by its world transform and tested against the world camera's frustum.
One wholly outside is skipped. While the environment's directional shadows are
on, the same box is also tested against the light's shadow view, computed by
the renderer's own `light_view_projection`: an object out of sight but inside
it is kept as a shadow-only pass (`FramePass::shadow_only`), drawn into the
shadow map and skipped by the colour pass, so it still casts into the view. The test is conservative: a box is
dropped only when all its corners lie beyond one plane. A frame whose
environment or light cannot be read culls nothing.

Each shadow map is then drawn from only what its own light reaches: the
renderer tests the same boxes against the sun's shadow view and the
spotlight's separately. A shadowed spotlight whose whole cone is out of the
camera's view gets no casters.

DRIFT is the proof. Its ship and wreckage are 165 drawn pieces; looking out of
the cargo hatch draws 32 of them, and facing aft in the cabin fewer than a
quarter. Looking forward down the cabin still draws almost all of them, behind
the bulkheads, which occlusion culling would answer.

</details>

## Not yet

<a id="font-fallback"></a>

### Font fallback and richer spans

There is no font fallback, and rich text has colour, bold and italic spans only.

Engine ❌ · Editor ❌ · Decay — · Proof —

<a id="tile-volume-terrain"></a>

### Tile volume terrain tools

Terrain-name painting, automatic supporting strata, side-face picking and slice views for tile volumes remain; see `docs/tile-system-2.md`.

Engine ❌ · Editor ❌ · Decay — · Proof —

## 3D foundation

<a id="orbit-camera-3d"></a>

### 3D orbit / third-person camera

`sindri.camera.orbit` and explicit `Camera.orbit` controls provide world-space follow, aiming, smoothing and 3D ray pull-in; `Camera.perspective_fov` changes FOV

Engine 🟡 · Editor 🟡 · Decay 🟡 · Proof 🟡 — parity row *3D orbit / third-person camera*

**Tested by:** [`crates/sindri-scene/tests/orbit_cameras.rs`](../../crates/sindri-scene/tests/orbit_cameras.rs), [`crates/sindri-runtime/tests/an_orbit_camera_project_plays.rs`](../../crates/sindri-runtime/tests/an_orbit_camera_project_plays.rs)

**Exercised in:** [`examples/orbit`](../../examples/orbit)

**See:** [`docs/cameras.md`](../../docs/cameras.md)

<details markdown="1">
<summary>Evidence</summary>

`examples/orbit` is an authored feature project with a walker, raised goal and
blocking wall. Decay changes the perspective FOV and orbit angles; the shared
runtime follows, aims, pulls in against the wall and recovers after the wall
is disabled. Its project test opens, compiles and runs to the goal. Native and
exported Chromium captures were visually inspected before and after recovery;
the browser fetched the exported assets and reported the scripted goal without
runtime or GPU errors. The flat-color example produces fourteen screenshot
colors, so its local smoke used an eight-color minimum plus blue-walker and
gold-goal pixel checks instead of the generic sixteen-color blank-frame gate. Scene
regressions cover immediate pull-in, smoothed recovery, sensor/layer/self
filtering, rotated and scaled parents, Z locks, invalid settings and payload
preservation. Editor Add Component now creates Camera Orbit from a real active
spatial target with a stable ID; a Camera is required. Invalid numeric or target
edits are refused before commands, retaining the previous component. Unit tests
exercise defaults, self/child/inactive/UI/unidentified exclusions, validation,
Undo/Redo and save/reopen. Native [review](../camera-orbit-editor-review.md) removes
the camera script from a scratch Orbit Camera Lab, authors orbit in the inspector
and reaches the walker goal with engine-owned pull-in/recovery. Selected Scene
view guides show the world-space focus, requested position/yaw circle and
actual camera pose during pull-in/recovery, with near-plane clipping and no
picking or world mutations. Parented target/owner, live poses, invalid targets,
overflow and a camera behind the Scene eye have regressions. Collision uses one
sight-line ray and synchronized obstacle poses; camera-volume sweeps and
Explorer's game/browser proof remain pending. Pointer lock has separate native,
browser and editor feature-lab evidence. This is new general camera
capability for Explorer in slice 6 of `docs/3d-update.md`.

Orbit Lab also exercises existing transform scale through normal keyboard
controls: 1 narrows the wall, 2 restores it and R resumes automatic removal.
Manual edits reactivate and retain the barrier. A synchronized center ray must
hit it before an outside ray can verify the narrow/wide state, preventing an
inactive/missing collider from counting as scale proof. Session regression
observes reactivation, repeated edits, orbit recovery/pull-in and the goal;
Chromium drives the same controls and captures both widths. Native
[scale review](../collider-scale-editor-review.md) verifies matching mesh/collider
guides, Undo/Redo, save/reopen, Play queries/goal and Stop restoring the saved
scale. This is feature adoption of the existing general 3D scale capability;
Explorer game proof remains open.

</details>

<a id="standard-material-factors"></a>

### Shared standard material factors

One numeric `MaterialFactors` type and GGX shader serve opt-in cubes, inline/cached geometry, voxel owners and imported primitives

Engine 🟡 · Editor 🟡 · Decay ❌ · Proof 🟡 — parity row *Shared standard material factors*

**Tested by:** [`crates/sindri-gpu/tests/standard_materials.rs`](../../crates/sindri-gpu/tests/standard_materials.rs)

**Exercised in:** [`examples/lighting3d`](../../examples/lighting3d)

**See:** [`docs/rendering-materials.md`](../../docs/rendering-materials.md)

<details markdown="1">
<summary>Evidence</summary>

Shared `MaterialFactors` and direct GGX now shade opt-in cubes, inline/cached
meshes, voxel roots and imported primitives. `sindri.material` authors linear
base color, metallic/roughness and emission, with checked ranges and per-entity
factor replacement. GPU comparisons, zero-light emission, mask-alpha and cache
reuse, scene undo and voxel residency regressions, native/browser swatches and
native editor edit/Undo/Redo/save/reopen review exercise the numeric foundation.
Core GLB emissive factors survive decoding/preparation and render without scene
overrides. Decoder/facade/resource tests, zero-light GPU readback, override
restoration, masked-shadow invariance and native/browser imported GLB controls
exercise this addition. Absent overrides preserve legacy/imported looks. Material
texture-bearing assets, unified alpha, emissive maps and Explorer game adoption remain
open; see [the material contract](../rendering-materials.md).

</details>

<a id="textured-geometry-normals"></a>

### Authored textured geometry normals

Cubes have outward face normals; inline surfaces accept validated optional XYZ normals and cached render vertices carry them

Engine 🟡 · Editor ❌ · Decay ❌ · Proof 🟡 — parity row *Authored textured geometry normals*

**Tested by:** [`crates/sindri-gpu/tests/standard_materials/normals.rs`](../../crates/sindri-gpu/tests/standard_materials/normals.rs)

**See:** [`docs/rendering-materials.md`](../../docs/rendering-materials.md)

<details markdown="1">
<summary>Evidence</summary>

Cubes carry outward face normals, while inline mesh documents and cached
render vertices can supply object-space normals for smooth lighting. Checked
components reject malformed vectors/counts; absent normals retain flat shading.
GPU comparisons with imported geometry exercise nonuniform scale, rotation and
reflection; world color/shadow pipelines correct reflected front-face selection.
Scene edit/history tests and native/browser smooth/flat ellipsoid controls prove
the feature. Textured vertices grow from 24 to 36 bytes; per-draw uniforms and
cache residency are unchanged. Editor authoring review, Decay access and Explorer
adoption remain open. See [normal semantics](../rendering-materials.md#textured-geometry-normals).

</details>

<a id="shared-lighting-integration"></a>

### Lighting

One authored ambient contribution plus one directional world light shade textured 3D geometry and voxel terrain in editor viewports and Voxel Lab, with one bounded directional shadow map

Engine 🟡 · Editor 🟡 · Decay 🟡 · Proof 🟡 — parity row *Lighting*

**Tested by:** [`crates/sindri-capture/tests/a_3d_lighting_project_plays.rs`](../../crates/sindri-capture/tests/a_3d_lighting_project_plays.rs)

**Exercised in:** [`examples/lighting3d`](../../examples/lighting3d)

**See:** [`docs/3d-lights.md`](../../docs/3d-lights.md)

<details markdown="1">
<summary>Evidence</summary>

`this.light` and `Entity.light` expose color, intensity, range, spotlight
half-angles and independent boolean enabled state from the shared typed surface.
Setters validate full candidates before mutation, including f32 narrowing and
cross-field cone bounds; failed writes retain payloads and whole colors are
atomic. Reads honor omitted defaults; Color alpha stays one. The enabled flag
changes illumination without deactivating the entity or stopping its scripts.
`examples/lighting3d` is feature proof for Explorer's planned lighting track:
its checked script animates parented points/spots and the sun, reaches lit/dark
Session goals and exercises cube, inline and imported geometry. Completion,
hover, generated docs and typed batch checks share the same metadata. Native,
real WebGPU and editor Play controls are recorded in `3d-lights.md`. In-tree
game adoption and local shadows remain
open; no new uniform or pass cost is introduced.

</details>

<a id="local-lights-3d"></a>

### 3D point and spot lights

Strongest-eight active points/spots, world-unit range/falloff, feathered half-angle cones and composed parent positions/directions share Lambert/GGX across meshes, voxels and imported models

Engine 🟡 · Editor 🟡 · Decay 🟡 · Proof 🟡 — parity row *3D point and spot lights*

**Tested by:** [`crates/sindri-gpu/tests/standard_materials/points.rs`](../../crates/sindri-gpu/tests/standard_materials/points.rs), [`crates/sindri-gpu/tests/standard_materials/spots.rs`](../../crates/sindri-gpu/tests/standard_materials/spots.rs), [`sindri-games/drift/tests/lighting.rs`](https://github.com/sindri-games/drift/blob/main/tests/lighting.rs)

**Exercised in:** [`examples/lighting3d`](../../examples/lighting3d), [`sindri-games/drift`](https://github.com/sindri-games/drift)

**See:** [`docs/3d-lights.md`](../../docs/3d-lights.md)

<details markdown="1">
<summary>Evidence</summary>

`sindri.light` now supports point lights with world-unit range. The strongest
eight active points shade primitive, inline/cached/voxel and imported geometry
through shared Lambert/GGX point lighting. Positions follow composed live
transforms and inactive ancestors suppress the light. Editor creation uses one
checked transaction and selected world-range circles; studio lighting omits
authored points. Native/browser feature controls and GPU/scene regressions are
described in [the 3D light contract](../3d-lights.md). DRIFT uses these lights; point-light shadows are absent.
Typed runtime light properties are described below. Points now share the
spotlight records
described below. The fixed uniform cost is 512 additional
bytes per color draw; shared buffers and spatial light assignment remain open.

Explorer has spotlights as feature proof; DRIFT uses a helmet spotlight. `sindri.light.kind = "spot"` uses composed world
position/forward with validated inner/outer half-angles in radians. Points and
spots share eight strongest-intensity slots, range falloff and Lambert/GGX
shading across world/voxel meshes and imported models. Cone strength feathers
with smoothstep between angle cosines. Color uniforms are now 960/1024 bytes for
textured/model draws (eight 64-byte light records, plus the model silhouette
color); a shadowed spotlight adds a depth pass and shadow draws while sharing persistent geometry. The editor creates down-facing
spots in one undo step and paints clipped selected inner/outer range cones.
Native/browser aimed/away controls and Scene/GPU/guide regressions provide
feature evidence. One selected spotlight casts shadows when world shadows are enabled; points and other spots remain unshadowed. Explorer adoption remains open; runtime light
controls and mounted-light feature evidence are described below and in `3d-lights.md`.

</details>

<a id="runtime-environment"></a>

### Runtime ambient and background controls

Typed entity environment access shares authored defaults and validates full candidates atomically

Engine 🟡 · Editor 🟡 · Decay 🟡 · Proof 🟡 — parity row *Runtime ambient and background controls*

**Tested by:** [`crates/sindri-decay/tests/environment.rs`](../../crates/sindri-decay/tests/environment.rs)

**Exercised in:** [`examples/lighting3d`](../../examples/lighting3d)

**See:** [`docs/runtime-environment.md`](../../docs/runtime-environment.md)

<details markdown="1">
<summary>Evidence</summary>

Typed `this.environment` / `entity.environment` address an existing authored
environment. Ambient intensity, RGB Color and RGBA background reads honor
defaults; writes validate the full payload before mutation and preserve unrelated
settings. Whole Color writes are atomic, fractional numbers stay fractional,
ambient alpha stays one, and stale/missing targets are runtime errors.
Lighting Lab extends its first two phases with cool/warm ambient and clear-color
changes, restoring original settings at the ready goal. Shared Session tests
observe the resulting lighting and frame clear; native/browser captures and
editor Play exercise rendering. This is feature proof for Explorer/Low Tide 3D's
planned lighting track, with in-tree game adoption and fog/post controls open.
Day/Night Lab below exercises the project clock and mounted-light integration. No renderer layout, resource lifetime or dependency changes.
See `runtime-environment.md` for the contract and validation evidence.

</details>

<a id="daynight-cycle"></a>

### Scripted day/night cycle

Day/Night Lab opens, compiles and plays two Decay clock configurations through sunrise/midday/sunset/night and a continuing goal

Engine 🟡 · Editor 🟡 · Decay 🟡 · Proof 🟡 — parity row *Scripted day/night cycle*

**Tested by:** [`crates/sindri-capture/tests/a_daynight_project_plays.rs`](../../crates/sindri-capture/tests/a_daynight_project_plays.rs)

**Exercised in:** [`examples/daynight`](../../examples/daynight)

**See:** [`docs/daynight.md`](../../docs/daynight.md)

<details markdown="1">
<summary>Evidence</summary>

`examples/daynight` is feature proof for Explorer and external Low Tide 3D's
planned lighting track. Its Decay-owned clock smoothly changes sun brightness,
color and rotation, ambient light and background through four phases. A moving
GLB carries a point and spotlight; night illumination works while the sun is
disabled. Real-project Session tests exercise two clock configurations, all
phases, composed night positions, continued motion after the goal, frozen hours
and independent night controls. Native/browser images isolate moving sun
shadows on imported ground with fixed model poses, and local illumination at
midnight. Native editor Play runs the same scene. See `daynight.md` for measured
evidence. No new host API, renderer path, dependency or engine time service;
in-tree game adoption and fog/post controls remain open.

</details>

<a id="retained-inline-meshes"></a>

### Retained inline mesh geometry

Immutable u32 resources share shadow/color buffers and survive independent draw-state changes

Engine 🟡 · Editor 🟡 · Decay — · Proof 🟡 — parity row *Retained inline mesh geometry*

**Tested by:** [`crates/sindri-core/src/component/decoded.rs`](../../crates/sindri-core/src/component/decoded.rs), [`crates/sindri-scene/tests/extraction/retained_meshes.rs`](../../crates/sindri-scene/tests/extraction/retained_meshes.rs), [`crates/sindri-gpu/tests/standard_materials/retained.rs`](../../crates/sindri-gpu/tests/standard_materials/retained.rs), [`crates/sindri-gpu/tests/standard_materials/normals.rs`](../../crates/sindri-gpu/tests/standard_materials/normals.rs), [`crates/sindri-capture/tests/a_3d_benchmark_project_plays.rs`](../../crates/sindri-capture/tests/a_3d_benchmark_project_plays.rs)

**Exercised in:** [`examples/benchmark3d`](../../examples/benchmark3d), [`examples/lighting3d`](../../examples/lighting3d)

**See:** [`docs/retained-meshes.md`](../../docs/retained-meshes.md)

<details markdown="1">
<summary>Evidence</summary>

Scene extraction reuses immutable geometry until its positions, UVs, normals,
indices or atlas rectangle change. Per-renderer weak caches upload once across
shadow/color draws and retire unused resources; older frames own their revision.
Checked edits/undo, lifecycle, real u32 drawing and shared shading have regressions.
Native/editor benchmark reports record zero settled geometry uploads with
unchanged draws/passes. Release browser exports exercise real u32 geometry,
shadows, smooth normals and live lighting. This is feature proof for the planned
Explorer/Low Tide 3D track; in-tree game adoption,
instancing, deduplication and culling remain open.

</details>

<a id="material-sidedness"></a>

### Authored material sidedness

Inherit, single and double face visibility share color/shadow policy across world geometry

Engine 🟡 · Editor 🟡 · Decay — · Proof 🟡 — parity row *Authored material sidedness*

**Tested by:** [`crates/sindri-gpu/tests/standard_materials/sidedness.rs`](../../crates/sindri-gpu/tests/standard_materials/sidedness.rs), [`crates/sindri-gpu/tests/imported_models/sidedness.rs`](../../crates/sindri-gpu/tests/imported_models/sidedness.rs), [`crates/sindri-scene/tests/extraction/material.rs`](../../crates/sindri-scene/tests/extraction/material.rs), [`crates/sindri-scene/tests/extraction/voxel_world.rs`](../../crates/sindri-scene/tests/extraction/voxel_world.rs), [`crates/sindri-capture/tests/a_3d_lighting_project_plays.rs`](../../crates/sindri-capture/tests/a_3d_lighting_project_plays.rs)

**Exercised in:** [`examples/lighting3d`](../../examples/lighting3d)

**See:** [`docs/rendering-materials.md`](../../docs/rendering-materials.md)

<details markdown="1">
<summary>Evidence</summary>

The material component carries a checked sidedness choice independently of numeric
factors. Inherit preserves imported primitive settings; other geometry is single-sided.
Explicit single/double choices govern both color and shadows, including reflected
transforms and lighting on visible backs. Policy edits retain geometry and voxel meshes.
Lighting Lab carries a back-facing orange panel and a single-sided native/WebGPU
control. Shared texture bindings, alpha unification and Explorer game adoption remain open.

</details>

<a id="render-material-profiles"></a>

### Shared render material profiles

Typed profile assets share numeric material factors and face visibility with explicit local overrides

Engine 🟡 · Editor 🟡 · Decay — · Proof 🟡 — parity row *Shared render material profiles*

**Tested by:** [`crates/sindri-scene/src/render_material/tests.rs`](../../crates/sindri-scene/src/render_material/tests.rs), [`crates/sindri-scene/tests/extraction/material_profiles.rs`](../../crates/sindri-scene/tests/extraction/material_profiles.rs), [`crates/sindri-scene/tests/extraction/voxel_world.rs`](../../crates/sindri-scene/tests/extraction/voxel_world.rs), [`crates/sindri-export/tests/render_materials.rs`](../../crates/sindri-export/tests/render_materials.rs), [`editor/src/scripts/tests.rs`](../../editor/src/scripts/tests.rs), [`editor/src/profile.rs`](../../editor/src/profile.rs), [`crates/sindri-capture/tests/a_3d_lighting_project_plays.rs`](../../crates/sindri-capture/tests/a_3d_lighting_project_plays.rs)

**Exercised in:** [`examples/lighting3d`](../../examples/lighting3d)

**See:** [`docs/rendering-materials.md`](../../docs/rendering-materials.md), [`docs/profiles.md`](../../docs/profiles.md)

<details markdown="1">
<summary>Evidence</summary>

Engine-owned render_material profiles carry checked numeric factors and sidedness.
References use the existing asynchronous profile pipeline and export dependency
walk, including inactive entities, later scenes and expanded prefabs. Explicit
local overrides are independent of profile values. Invalid editor reloads retain
last-valid values; extraction snapshots values without replacing geometry.
Lighting Lab shares three profiles across six objects and carries inline-equivalence
and shared-edit controls, exercised in native and real Chromium/WebGPU captures.
Native editor review covers creation, selection/history, validated Save/correction,
reload, reopen and Play. Material texture ownership, unified alpha and in-tree
game adoption remain open.

</details>

## 3D rendering

<a id="model-occlusion-silhouettes"></a>

### Imported-model occlusion silhouettes

Optional muted model silhouettes keep Causeway units visible behind elevated terrain.

Engine ✅ · Editor ❌ · Decay — · Proof ✅ — parity row *Imported-model occlusion silhouettes*

**Tested by:** [`crates/sindri-scene/tests/extraction/models.rs`](../../crates/sindri-scene/tests/extraction/models.rs), [`crates/sindri-gpu/tests/imported_models/occlusion.rs`](../../crates/sindri-gpu/tests/imported_models/occlusion.rs)

**Exercised in:** [`sindri-games/causeway`](https://github.com/sindri-games/causeway)

**See:** [`docs/model-occlusion.md`](../../docs/model-occlusion.md)

<details markdown="1">
<summary>Evidence</summary>

`sindri.model.occluded_color` opts into a depth-tested flat RGBA pass. Opaque
non-subject geometry fills depth first, then silhouettes, then normally lit
subjects. Shared geometry, material facing and cutouts are preserved. No
subject self-occlusion; opted-in subjects do not reveal each other. Filled
silhouettes may accumulate alpha where primitives overlap; transparency can
cover them. JSON authoring only; editor color interaction is not proven.

</details>
