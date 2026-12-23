# Imported models

Status: bounded static GLB decoding, reusable GPU rendering, scene references,
external-project export and native/browser project loading are implemented.
The actual Low Tide cutaway crawler has been visually inspected in native
offscreen Sindri and exported WebGPU Sindri. This is static model support, not
the whole glTF specification or completed imported-model editor UX.

## Asset boundary

`sindri-assets::ModelAssetDecoder` consumes bytes from the normal asynchronous
asset source/queue/store pipeline. It accepts self-contained binary GLB 2.0,
using `gltf` with `utils` and `names`, without the library's filesystem importer.
Neither GPU ownership nor synchronous browser I/O belongs to this decoder.
`AssetLoader<ModelAssetDecoder>` coalesces repeated requests by logical asset ID.

`ModelAsset` retains nodes in their original index order, names, children,
local column-major matrices, scene roots, and mesh references. Geometry is
stored once per mesh primitive even when multiple nodes reference it. Matrices
are glTF Y-up already; do not convert source construction coordinates again.
The renderer bridge must multiply the entity world matrix by each accumulated
node matrix, retaining local node data for later independent manipulation.

Primitives retain positions, normals, UV0, material indices, and 16-bit or 32-bit
indices. Non-indexed triangles acquire sequential 32-bit indices. Missing
normals are generated from triangle geometry; missing UVs are zero only when
the primitive does not need a texture. Base-color factors are linear RGBA.
Materials retain metallic/roughness factors, linear RGB emission, double-sidedness
and alpha cutoff. Embedded PNG/JPEG albedo, normal and packed metallic/roughness
images use the existing texture decoder. All three slots use `TEXCOORD_0`
and retain their sampler wrap and filter settings.

## CPU collision preparation

`ModelAsset::collision_mesh(ModelCollisionLimits)` produces owned positions and
triangle indices in model space, with one source range per instantiated node,
mesh and primitive. It walks selected roots depth-first in authored order and
accumulates column-major local matrices. Repeated meshes expand at each selected
node; unreachable nodes stay out. Entity world transforms remain the host's
responsibility. No coordinate conversion, material filtering, welding, hull
construction, physics body or runtime collider is implied.

This foundation is added for the planned Explorer showcase. Assets own CPU
geometry preparation; physics will own backend geometry and queries; scene and
runtime will bind logical model references through shared geometry resources.
The asset crate acquires no physics, renderer, scene or new math dependency.

Reflection reverses each triangle's second and third index, preserving authored
orientation under negative node determinants. Both decoded index widths and
generated non-indexed triangles produce checked u32 indices. Per-part vertex and
triangle ranges retain original node, mesh and primitive indices. Normals, UVs
and materials do not enter collision preparation; masked holes therefore have
no implied collision policy.

Default limits allow 65,536 selected hierarchy nodes, 1,000,000 expanded
vertices and 1,000,000 triangles, counting repeated instances. Traversal is
iterative, including deep chains. Limits are checked before expanding pending
children, appending geometry or copying indices. Vertex indices also stay within
u32 range. A caller can supply other limits; zero rejects nonempty data.

Preparation validates the selected traversal and geometry even when public
asset fields were edited after decoding. Missing/repeated nodes, missing meshes,
empty/incomplete/out-of-range triangles, nonfinite vertices, singular/projective
transforms, overflowing accumulated matrices/positions and degenerate transformed
triangles return `ModelCollisionError`. Unselected data is not revalidated here;
the decoder remains responsible for the complete GLB. Failure returns no partial
mesh and never changes the original model. Affine matrix products and triangle
area checks use f64 intermediates with checked narrowing to model-space f32.

Six native regressions use the existing static GLB fixture and cover hierarchy,
reused meshes, source ranges, both index widths, non-indexed geometry, reflection,
exact bounds, 8,192-node traversal and malformed mutable data. The inspector
prints 15 vertices, five triangles and five primitive instances for that fixture:

```bash
cargo run -p sindri-assets --example model -- \
  crates/sindri-assets/tests/fixtures/models/static-model.glb --collision
```

This is CPU preparation proof. Physics now provides immutable static triangle
resources and standalone keyed groups with native query/landing/replay tests;
see [the physics contract](physics.md#static-triangle-geometry). Standalone convex
hull resources and mixed rigid bodies now have native landing/control/replay
tests as well. Static model scene bindings and native/browser/editor-session
feature proof are described below. Explicit convex model scene bindings now have native regression proof;
automatic convex loading/authoring and Explorer game proof remain pending.

## Renderer boundary

`sindri-render::RenderModel::new(ModelData)` validates immutable geometry,
materials, images and hierarchy without depending on assets or scenes. The
public facade adapts decoder data once; hosts share `Arc<RenderModel>`
instances. The original
node names, indices, local matrices and mesh references remain available; a
separate list accumulates selected-scene node matrices for drawing.

`FrameCommand::Model` carries that shared resource and the entity world matrix.
The GPU cache uploads each mesh primitive and base-color image once, reuses
them across nodes, instances and frames, and releases entries when the resource
loses its last owner. Cache statistics expose residency, uploads and draws.
Each draw has an independent reusable uniform slot.

The model vertex path retains normals and UVs instead of converting through
inline `SurfaceMesh` or the existing position/UV/AO vertex format. Both index
widths are used directly by the GPU. Drawing composes entity and hierarchy
matrices, transforms normals by inverse transpose, writes/tests depth, and
handles mirrored instances and double-sided materials. Embedded base-color
textures are sampled as sRGB, factors are linear, and alpha masks discard.
Normal and metallic/roughness maps read linear texels from the same uploaded
image through a separate view. Roughness is the green channel and metalness
is the blue channel, each multiplied by its material factor. A normal map uses
RGB tangent-space normals and applies the glTF `scale` to its X and Y components.
The renderer derives the tangent frame from world-space position and UV0.
Mirrored UVs preserve the orientation of both axes, and collapsed UVs fall
back to the imported vertex normal. This works for section-batched voxel
geometry, which shares the source GLB's images.

A texture is uploaded with every smaller copy of itself, down to one texel, so
a surface seen from far away settles to its average instead of shimmering. The
glTF minification filter decides: a texture that names no filter, or one of the
`MIPMAP` filters, gets them, and plain `NEAREST` or `LINEAR` reads the
full-size image alone. Color is averaged as light, normal and
metallic/roughness maps as plain numbers. A material with an alpha cutoff keeps
the same share of its texels at every size, so leaves and grates do not
dissolve with distance. Fully linear textures are also sampled along the slant
of the surface (8x anisotropy, where the device has it), which keeps floors
sharp at low angles. The copies are made on the CPU when a model is first
drawn and take a third more texture memory: about 0.4 ms for a 128-pixel
image and 0.1 to 0.2 s for a 2048-pixel one.
Ambient plus the existing directional world light uses metallic/roughness
factors in a direct GGX lighting approximation, and a scene's sky and rooms
light it by roughness (see [realistic light](realistic-light.md)). An emissive
texture lights part of a surface, and an occlusion texture's red channel holds
back that surrounding light. Models now cast into and receive the
same directional shadow map as textured world geometry and use its shared WGSL
fog calculation. Shadowing attenuates direct diffuse/specular light, preserving
ambient fill. Fog supports distance, exponential density and low-altitude terms.
Model bind groups are invalidated when the shadow-map resolution changes, while
geometry and embedded textures stay resident. Each color uniform is 400 bytes.
The existing cube/mesh lighting formulas and vertex layouts are unchanged;
shared materials and one lighting formula are still pending.

`set_fog` applies to models as well as world meshes. Editor viewports already
forward authored fog; shipped player/capture hosts do not yet forward it. Model
fog GPU evidence therefore does not claim authored browser fog delivery.

Invalid render resources and singular/nonfinite model matrices return typed
errors. Geometry buffers and image dimensions are checked against device
limits before upload. The pipeline uses target-independent wgpu APIs.

## Scene and facade boundary

A scene entity references an external asset without embedding its vertices:

```json
{ "components": { "sindri.model": { "asset": "models/crawler.glb", "layer": 0 } } }
```

`ModelComponent` validates the logical `AssetId`. `referenced_models(world)`
deduplicates all references, including inactive entities needed by future scene
switches. Hosts decode once, call `sindri::model::prepare` once per asset and
bind the shared resource with `SceneExtractor::bind_model`. Missing bindings
name the asset in a typed extraction error. Active instances extract into the
opaque 3D stage with the authored layer, world camera and entity world matrix.
The facade performs the conversion so neither scene nor render depends on the
asset crate. Local node matrices remain Y-up and are never converted twice.
The component has no invented default model. The editor completes Add Component
with the first supported GLB in the project, and its asset field uses the model
picker described below.

## Supported subset and diagnostics

Only triangle primitives and one embedded binary buffer are supported. External
buffer/image URIs, sparse accessors, nontriangle geometry, blending,
morph targets, more than four joints for a vertex, and authored tangent attributes
fail with an asset-aware `AssetDecodeError`. Required extensions fail explicitly.
Optional extensions and cameras produce retained warnings and do not drive
Sindri lighting or cameras. Hosts must report these warnings.

A skinned model is drawn at rest, or in a pose sampled from its clips and mixed
between them, with its shadow and culling box following the joints. Put
`sindri.animation.model` beside `sindri.model` to play one (see below). A
skinned mesh has no collision shape, since it has no fixed one; give a
character a capsule. Clips
keep translation, rotation and scale with step or linear keys. Cubic spline
curves, morph target weights and nodes placed by a matrix are left out of a
clip with a warning, so an unskinned model with such a clip still loads.

Buffer views and accessor ranges are checked before the library's geometry
readers run. Attributes must have matching lengths and finite values, indices
must form complete in-range triangles, and node cycles/multiple parents fail.
This is a deliberately bounded model import, not the whole glTF spec.

## Verification

`crates/sindri-assets/tests/fixtures/models/static-model.glb` is a deterministic
small fixture with two mesh primitives/materials, both index widths, a reused
mesh, parent/local transforms, non-indexed geometry, and one embedded texture.
Its sibling `generate.py` reproduces it using the Python standard library.
Decoder tests cover these plus malformed ranges, cycles, unsupported features
and repeated asset requests. Renderer tests cover hierarchy and invalid resource
validation. The GPU imported-model test reads back material/texture pixels,
checks distinct instance uniforms, mirrored-instance depth, both index widths,
and one upload across repeated draws, followed by residency release. Scene and
facade tests cover logical references, world transforms, disabled discovery and
conversion without an axis change. Native queue tests bind repeated scene
references to one resource. Export tests cover project-root/asset-directory
layouts, repeated references, other scenes, placed prefabs, original bytes/hash,
and missing/malformed model diagnostics. No unit
test depends on the external crawler.

Inspect an actual file without claiming a render proof:

```bash
cargo run -p sindri-assets --example model -- path/to/model.glb
```

## Project loading and export

`AssetKind::Model` identifies binary GLB assets in the manifest. Export walks
all listed scenes and expanded prefab worlds, including inactive references,
validates models through the same decoder and packages original bytes under
the existing content hash. Repeated references produce one manifest entry.
Projects with assets beside `sindri.toml` and those using `assets/` both work.
Missing files and unsupported/malformed GLBs stop export with named diagnostics.

Both of `sindri-player`'s sources load models. The browser source sizes a
model queue from the manifest, verifies fetched bytes and decodes them; the
native source (`sindri-player <project>`) decodes every `.glb` under the
project's assets. `Player::install` prepares and binds each logical model once,
and reports each decode warning against its asset ID. `project-capture` and
`project-benchmark` bind every `.glb` the project holds through the filesystem
source and the same asynchronous queue and decoder, so a scene reached later,
or a prefab spawned later, draws without a load. None reparses model instances
during extraction. Every host applies authored ambient and directional lighting
before drawing. A project's assets are `assets/` when it has one and the
project root otherwise (`sindri_runtime::project::assets_root`), as export
reads them.

## External crawler proof

[Low Tide PR #1](https://github.com/vardirhq/low-tide-3d/pull/1) references the
unchanged `Low_Tide_Kit/starter_crawler_cutaway.glb`. Native and Chrome headless
WebGPU captures at 1200 × 1000 were visually inspected on 2026-10-09: the tracks,
ramp, wood deck, furniture and cabin are visible with correct Y-up orientation,
material colors and orthographic three-quarter framing. The model has 177
nodes, 19 meshes, 85 primitives, 16 materials and no base-color textures.
No construction-coordinate conversion, inline vertices or replacement art is
used. A simple seabed, ambient light and directional sun are authored in the
external scene; no Low Tide behavior is added to engine crates.

The export carried the scene, a solid ground texture and the original
888,192-byte GLB, SHA-256
`de9a1ec5d3d99cd8e2ca47ebe7e48d9fb202ccd4fddd09be85b6ea4818730ec2`.
Browser smoke confirmed WebGPU, loading completion and HTTP delivery of all
three kinds. See the external project's
[proof and reproduction commands](https://github.com/vardirhq/low-tide-3d/blob/poc/isometric-crawler/docs/POC.md).
That historical proof has shadows disabled. Model shadow reception is now
implemented; imported-model shadow casting is now implemented.

## Editor boundary

The editor loads the models a scene and its prefabs name through the same
queue and decoder as its textures (`editor/src/textures/models.rs`), prepares
each once and binds it to both the Scene and Game views' extractors. A changed
file is loaded again and rebound. Decode warnings and failures are console
lines. Until a model arrives, or when its file will not decode, the editor's
tolerant extraction draws the rest of the scene and names the waiting entity
as a problem; a game still fails on an unbound model, because every host binds
before it draws. Both render-model and static-model-collider `asset` fields now
declare `FieldMeaning::Asset(AssetKind::Model)`. The inspector offers project GLBs
(case-insensitive extension matching), keeping glTF/OBJ/FBX files visible in the
project browser without offering them as supported model choices. References
remain typeable and schema checked. Add Model and Static Model Collider complete
their field templates with a real project GLB; without one they are withheld.
Rendered models belong to world space, and static collision cannot share its
owner with other physics bodies, colliders or characters. Render and collision
fields have separate widget scopes and separate component undo entries; a drag
within a component still merges. Native directory suffix discovery also ignores
ASCII case without changing asset IDs, so a chosen `.GLB` runs natively.

Native [authoring review](model-collision-editor-review.md#model-asset-authoring)
verifies independent selections, Undo/Redo, Add Model, save/reopen and Play using
a different GLB wall, then opens that authored project in the real native player
window and visually verifies wall obstruction and the walker on the goal pad. This is general authoring for the imported-content track,
requested by external Low Tide; Explorer's in-tree game adoption remains open.
Thumbnails, model drops, triangle picking, node inspection and material overrides
remain in [the 3D update](3d-update.md).
External Low Tide is the request that found this gap; it does not by itself
satisfy this repository's in-tree game proof rule.

## Explicit runtime collision binding

A decoded `ModelAsset` can now be delivered to
`Session::bind_model_collision(id, &asset)` for an authored
`sindri.physics3d.model_collider` reference. CPU preparation expands the selected
GLB hierarchy once; the scene driver owns static geometry and applies composed
positive scale, pose changes and lifecycle on its shared fixed step. Rendering
and collision references are independent. Native Session tests use the binary
GLB fixture for character obstruction, checkpoint replay and asset replacement.
See [scene ownership and limitations](physics.md#static-model-scene-ownership).

This is an explicit host API. Shared asset discovery and export include
collision-only references, including inactive entities and prefab contents, and deduplicate render/collision uses.
Export verifies and ships the original GLB bytes. The shared native/browser
player now prepares collision only for authored model-collider references after
loading completes, before starting Session. Discovery expands every project scene
and prefab, including instance overrides and inactive entities, so later scenes
and spawned content already have bindings. Missing assets or failed collision
preparation report the logical asset ID. Render-only models need not contain
valid physics geometry. Native headless `ProjectRun` loads only authored collision
references through the filesystem worker queue before stepping, including later
scenes and spawnable prefabs, in both project asset layouts. Render-only model
bytes remain a drawing host's responsibility.

Editor Play binds decoded collision models from its asynchronous asset queue
before creating the recording or starting scripts. Startup discovers the live
world's unsaved edits, inactive entities, declared later scenes and expanded
spawnable prefabs. Later-scene collision assets remain retained for the run.
If an asset is still loading, Play reports its ID and stays stopped; retry when
loading completes. Missing, malformed and invalid collision geometry also keep
Play stopped. A successful GLB reload replaces render and collision resources
before the next step; failed collision preparation retains the previous binding.
Stop releases Play-only retention and restores the authored world. New collision
asset references introduced during a run require stopping and starting Play again.

[Model Collision Lab](../examples/model-collision/README.md) is the player feature
proof: one GLB supplies the rendered ground/wall and static collision, while
Decay drives the walker into the wall and around it to a goal. The native player
regression opens/compiles the project and steps the keyboard route through
Session. Editor Play and `ProjectRun` now run the same obstruction/bypass/goal
route with matching world state at every step; checkpoint restoration and replay
retain wall collision. Headless regressions cover collision-only layouts,
inactive missing/malformed assets, later scenes and nested prefab overrides.
The exported browser smoke plays the same route with ordinary keyboard
input, verifies the GLB fetch and checks runtime/GPU errors. A native editor
[review](model-collision-editor-review.md) verifies the goal, moved-wall reload,
invalid-reload retention, Save refusal and Stop restoration. It remains feature
proof; Explorer game adoption is open.
Convex model scene authoring and Explorer proof also
remain scheduled in slice 6; rendered GLBs do not automatically acquire collision.


## Explicit convex model binding

`Session::bind_model_convex_collision` prepares at most 4,096 expanded vertices
from a decoded selected GLB hierarchy, then builds shared scene-owned volumetric
geometry. The `sindri.physics3d.model_convex_collider` component can share a rigid
body and primitive pieces; a single hull fills all model gaps and concavities.
Planar/oversized/invalid geometry fails atomically. Positive composed nonuniform
scale, dynamic writeback, lifecycle and checkpoint-aware replacements have native
scene and Session regression evidence. See [ownership and limits](physics.md#convex-model-scene-ownership).
Convex-only references now participate in discovery/export and asynchronous
player loading, native headless runs and editor Play. Discovery retains all
representations needed per logical asset, and atomic preparation prevents a
failed hull reload from partially replacing shared triangle collision. Editor
Add Component uses a project model and enforces compatible ownership. Model
Collision Lab exercises a falling imported prop and a Decay impulse/travel goal;
Explorer adoption remains open.


Convex-model prefabs also accept Decay motion commands immediately after spawning,
before their first physics body is materialized. Project discovery preloads
spawnable prefab GLBs, while scene synchronization supplies actual scaled hull
mass for queued impulses. Model Collision Lab uses a typed prefab export to
spawn its prop, verifies copied pending reads and reaches its existing prop goal.
See [the spawn-window contract](physics.md#convex-model-spawn-window-controls).

## Shared shadow reception and fog proof

`crates/sindri-gpu/tests/imported_models/effects.rs` renders a textured caster and
an imported receiver through the real prepared-frame encoder, reads back pixels,
and checks map resizing (256 → 1024 → 256) while moving the caster,
shadow disable/restore and one retained
model upload. A second regression checks full distance, exponential and height
fog on both model and cube pixels, then exact restoration after disabling fog.
Existing material, hierarchy, normals, mirrored-instance depth and cache tests
remain in place.

`scripts/browser/prepare-model-receiver.py` derives a small control from the
checked 3D Benchmark project and its unchanged startup/ready script. Model
Collision Lab's original GLB provides green ground and an orange wall; the
textured cube and, since model casting landed, the imported wall cast shadows. Native and real Chromium controls compare shadows
on/off and require more than 100 darkened green pixels, proving reception on
imported geometry specifically. CI retains both captures. This is feature proof
for the planned Explorer showcase; in-tree game adoption remains open. Unified materials, world-mesh cutout casting and game adoption remain separate work.

## Imported shadow casters

The model shadow renderer walks the same retained node hierarchy and cached
primitive buffers as color rendering, composing entity × accumulated node
matrices. It handles both index widths, mirrored orientation and authored
single/double-sidedness without duplicating geometry. Its depth-only fragment
shader samples the embedded base-color texture with the authored sampler,
multiplies material alpha and discards below the alpha-mask cutoff. Opaque
materials cast solid silhouettes regardless of texture/factor alpha. World
cube/inline/voxel cutout shadows remain a separate gap.

Shadow draws use independent reusable 96-byte uniform slots and bind only their
material texture/sampler, never the depth map they write. The color draw keeps
its separate 400-byte slot. The shadow stage reports typed model failures through
`FrameEncodeError`; malformed transforms do not become silent missing casters.
One asset upload serves shadow and color. `ModelCacheStats.draws` retains its
color-primitive meaning; `MeshDrawStats` includes both stages.

Three GPU regressions cover retained primitive instances and both index widths,
consecutive submissions, material/texture alpha holes and fully masked surfaces,
opaque-mode alpha, mirrored/single/double-sided facing and typed frame errors.
The existing moving-caster/map-resize and fog tests still pass. The generated
`--model-caster` control contains only imported geometry (green ground/orange
wall and a purple GLB box). Native and real WebGPU shadow on/off comparisons require
darkened green receiver pixels and the reused startup/ready goal; CI retains
both pairs. This is feature proof for planned Explorer adoption, not completed
in-tree game integration. Models now cast and receive; shared materials, improved
filtering/cascades and shipped-host authored fog delivery remain open.

## Authored numeric material overrides

A model owner may carry `sindri.material`. Shared numeric factors replace its
primitive base-color/metallic/roughness factors and add emission through the same
GGX shader as opt-in world meshes; original embedded textures, masks and sidedness
remain owned by each primitive. Normal maps still perturb the normal, and
packed textures multiply the current roughness and metalness factors. Alpha
overrides affect color and shadow masks.
Removing the component restores imported factors, without geometry uploads.
This is an entity-wide override, not node/primitive inspection or a shared
material asset. Core GLB emissive factors, strengths and maps are retained and
rendered; full material unification remains open.
See [the contract and proof](rendering-materials.md). Model color uniforms are
now 416 bytes; 96-byte shadow uniforms remain unchanged.

## Authored GLB self-emission

The importer preserves core glTF `emissiveFactor` as linear RGB (default zero,
finite 0–1), and preparation carries it into each shared primitive surface.
Rendering adds it independently of world lighting before fog. Entity material
overrides replace it; removal restores it without geometry uploads. Emission
does not affect alpha masks or shadow coverage. `KHR_materials_emissive_strength`
multiplies the factor, so a lamp can glow brighter than white: an `hdr` world
keeps that for its exposure and bloom, and any other world shows the same color
at white. Other extensions are unchanged (required extensions rejected, optional
extensions warned/ignored). Decoder, facade, GPU readback and native/
browser GLB controls exercise the path. See [material evidence](rendering-materials.md).
This feature proof precedes Explorer game adoption.

Optional [occlusion silhouettes](model-occlusion.md) reveal model subjects behind opaque terrain.

## Playing a model's clips

```json
"sindri.model": { "asset": "models/hero.glb" },
"sindri.animation.model": {
  "playing": "walk", "speed": 1.0, "fade": 0.2, "once": ["jump", "attack"]
}
```

`playing` is a clip's name in the GLB, or `null` for the pose the model was
made in. Clips repeat, except those in `once`, which hold their end. `fade` is
how many seconds a change of clip takes. A change made during another carries
on from the pose the model is in, so nothing jumps. Changing `speed` scales
the clip and not the fade.

`Session` holds where each clip has got to, beside the world, so playing one
does not change the scene. It keeps times and not poses: a host tells it how
long each model's clips are, as it tells it about model collision, so
`Animation.is_finished` gives the same answer in a test that draws nothing.
The pose is worked out where the model is drawn. Outside Play a model stands
as its clip begins, except a selected one in the Scene view, which plays. The
inspector lists the model's clips to choose from, with how long each lasts and
whether it plays once.

A clip the model does not have is reported on each step, with the names it does
have, and the model rests. A clip with no name in the file cannot be played.
Models sharing a GLB share its geometry, but each animated one is drawn on its
own.
