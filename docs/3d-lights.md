# 3D point and spot lights

This is feature proof for Explorer's planned lighting track. DRIFT uses the helmet spotlight. GLB light import and point-light shadows remain open; 2D lights have their own independent contract.

`sindri.light.kind` accepts `directional` (the default), `point` or `spot`.
Existing scenes keep their directional light. `enabled` defaults to true and
controls illumination independently of entity activity. All kinds carry color and
intensity; `range` defaults to eight world units and must be finite and
positive. A local light requires finite nonnegative linear RGB and intensity.
The first active directional light remains the sun. Invalid lights fail strict
frame extraction; the editor's tolerant extractor reports them and omits their
contribution.

Local-light positions come from the composed entity transform every rendered
frame. Moving, turning or scaling a parent moves its light; a point's rotation
has no effect, while a spot shines along the composed forward axis (`-Z`). Range
and cone angles ignore entity scale. An inactive entity or ancestor removes its
contribution. Disabled and zero-intensity local lights consume no slot. Scene extraction
validates all lights, then selects the eight that light the world camera's
position most: each light's intensity scaled by `1 / (1 + (distance / range)²)`
from the camera, so a dim lamp at the player outranks brighter lights across the
level. A world with no camera ranks by intensity alone; stable world iteration
breaks ties. Selection is shared by every geometry kind. There is no per-object
light assignment yet: a frame still carries eight lights in all.

The renderer accepts eight optional `LocalLight` values on
`WorldLighting.local_lights`. `validate` returns a typed field error; invalid
low-level values pack as disabled lights. Cubes, inline/cached meshes, voxel
meshes and imported primitives use the same world-space local-light function.
Standard materials use the shared GGX response; legacy world materials use
Lambert diffuse. Ambient fill is added once. For distance `d` below range `r`,
radiance scales by `(1 - (d / r)^2)^2 / max(d*d, 1)`: finite near the source,
inverse-square beyond one world unit, smoothly zero at the range. A surface
exactly at the source has zero directional contribution. Local light is added
before fog and post.

Spots add `inner_angle` and `outer_angle`, half-angles in radians, defaulting
respectively to 20° and 30°. Validation requires `0 <= inner < outer <= pi/2`
and distinct f32 cosine values, including on non-spot kinds so switching kinds
retains valid settings. Inside the inner cone the light has full strength;
between the two boundaries it fades with smoothstep in cosine space; outside it
contributes zero. The same eight slots select points and spots together, without
an extra pass. Raw invalid renderer inputs pack as disabled lights.

When authored world shadows are enabled, the first selected valid spotlight has a
separate 1024×1024 shadow map. Its projection follows the composed light transform;
off-screen casters are retained for its frustum. Only casters inside that
frustum are drawn into the map, and none are while the whole cone is out of the
camera's view. Other local lights, including
all point lights, remain unshadowed and may illuminate through walls. One
spotlight shadow map is supported per frame; an atlas and point-light shadows
are future work.
Emission still lights only its own material. World-mesh AO applies to point
shading as it does to sun shading; imported geometry still has no authored
mesh-AO channel.

Each color draw carries eight 64-byte records, including empty slots. Textured
color uniforms are 960 bytes and model color uniforms 1024 bytes (including the optional silhouette color); shadow uniforms and retained geometry are shared. An active shadowed spotlight
adds a depth pass and shadow draws. Batching, shared
light buffers and whole-frame performance targets remain open. The fixed 3D
workload now uploads 317,824/295,360 uniform bytes with shadows on/off,
retaining 602/301 draws and 603/301 passes.

The editor offers Create Point Light and Create Spot Light, with one checked
spawn/undo transaction, and the existing Light kind/color/intensity/range
inspector. Cone angles use degree controls in the editor; scenes store radians.
Invalid inspector light edits are rejected before commands are emitted, retaining
the last valid payload and undo history. Externally authored invalid lights still
use the strict/tolerant extraction policy above. A selected point shows three clipped world-space range circles and a
pickable center icon. Selected spots show inner/outer cone rings at the radial
range cutoff plus four rays each; spots also show their forward arrow. Create
Spot Light starts at `[0, 2, 0]`, aimed down, with intensity/range eight. Guides
use composed rotation and world units, clip at the near plane and do not author
geometry. Scene studio lighting replaces sun, points and spots; Game and
authored Scene lighting use the extracted set.

Scene tests cover composed moving/turning/scaled parents, disable/re-enable,
camera-weighted eight-light selection and invalid overflow lights in strict/tolerant modes.
GPU controls compare standard point shading across primitive, inline/cached and
imported geometry, legacy diffuse, range, zero intensity, facing, invalid input,
multiple lights, consecutive changes and retained cache uploads. Native/browser
controls generated by `prepare-point-lights.py` reuse the checked 3D Benchmark
assets and ready script; only the scaled/turned light carrier's active state
differs. CI retains both captures and verifies red and blue surface lighting.

## Point-light verification (before spotlight extension)

Final local preflight passes 1,474 native tests across render/GPU/scene/editor;
all 11 catalog tests pass (1,485 unique). All 56 GPU-package tests repeat with
GPU/timestamps required. Warning-denied workspace Clippy/WASM, format/file-size
checks and native/editor authored-color captures pass. No dependencies or Decay
scripts change; generated light metadata includes point kind and range.

The native 960×540 pair brightens 97,490 pixels (9,083 red, 66,347 blue). Fresh
Chromium brightens 97,397 (9,016 red, 66,149 blue), fetches all six original
assets and reaches ready in both controls without runtime/GPU errors. The
ambient-only off control deliberately has four colors; its browser smoke uses a
scoped threshold, while the default remains eight. Existing 300-prop browser
shadow controls retain 2,110 changed and 2,088 darkened pixels.
Standalone/editor three-frame shadow controls verify the exact updated counters
and nonzero GPU timestamps. These are correctness checks, not a performance
claim.

Native editor review selects the parented warm point and inspects its clipped
range guides, edits range 6 to 3, saves, undoes/redoes and restores 6. Create
Point Light persists position `[0, 2, 0]`, intensity 8 and range 8, and one
Undo/Redo removes/restores the whole entity. Reopen/Play reaches the reused
ready goal with colored lighting on imported and world geometry; Stop/save
restores the authored 13-entity scene. The review uses X11/software Vulkan;
broader GPU and native-platform review remains open.

## Spotlight verification

Spot cone GPU regressions aim the same light left/right across each world mesh
path and imported geometry, compare RGB, exercise feathering, legacy diffuse,
invalid raw inputs and retained geometry across updates. Scene regression mixes
points/spots past the shared capacity, rotates a scaled parent, checks world
position/direction and refuses invalid angle pairs in strict/tolerant
extraction. The editor guide regression checks selection, composed direction,
scale independence and behind-camera hiding. `prepare-spot-lights.py` derives
the same checked Benchmark assets/ready script; controls differ only in local
pitch, aiming colored cones down toward surfaces or up into empty sky. CI
retains native/browser pairs and reuses the local-light RGB comparison.


Final local validation covers 1,490 unique native/catalog tests: the four-crate
preflight's 1,478 tests, the additional inspector-command regression, and all
11 catalog tests. All 57 GPU-package tests run again with Vulkan/timestamps
required. After the authoring fix, repeat all editor tests, warning-denied
native checks, workspace Clippy/WASM and the native editor build. Regeneration,
format/file-size gates and native authored-color verification pass. There are
no dependency or Decay-script changes.

Native spotlight controls brighten 34,135 pixels (3,965 red and 26,020 blue);
rebuilt Chromium brightens 34,093 (3,955 red and 25,974 blue). All six browser
cases fetch six assets and reach ready without runtime/GPU errors: spot
on/away, point on/off and original 300-prop shadow on/off. Point controls retain
97,490/97,397 brightened pixels and browser shadows retain 2,110 changed / 2,088
darkened pixels. Inspect both spotlight captures; three consecutive standalone
shadow frames verify the updated counters and nonzero GPU intervals. The final
editor on/off three-frame reports match the same physical counts and bytes,
with required nonzero timestamps. The native editor authored-color capture
passes at 1400×1000.

Native X11/software-Vulkan editor review selects the parented warm spot, pulls
back to inspect both clipped cone rings and degree controls, rejects a 10° outer
angle below the inner cone without altering the saved 0.75-radian value, and
saves a valid 50° edit. Undo/Redo restores/reapplies it, then restores the
original cone. Create Spot Light saves its down-facing transform, intensity and
range eight, and 20°/30° cones; one Undo/Redo removes/restores the whole entity.
Reopen/Play reaches the reused ready goal with the authored spot pools, and
Stop/save restores the 13-entity scene with two spots. This remains feature
proof; scripted mounted-light and in-tree game proof are separate requirements.

## Typed runtime light access

`this.light` and an entity's `.light` expose `Color`, numeric intensity/range and
inner/outer half-angles, and boolean `enabled`, through one typed host surface.
Reads honor omitted defaults. Every write validates a full candidate before
committing; an error keeps the old payload. Whole Color writes are atomic and
channel writes retain other channels. RGB is finite and nonnegative; Color
alpha is one and writes must keep it one. Non-finite/overflowing values, invalid
cone intervals, absent lights and stale references report runtime errors.

`enabled` changes illumination independently of entity activity, so a light's
own script continues ticking while off. Inactive ancestors still suppress it.
Directional selection skips disabled suns; points/spots consume no slots when
disabled. Position and direction continue to derive from live composed transforms.
No renderer uniforms or passes change in this slice.

`examples/lighting3d` is a feature example for Explorer's planned lighting track,
not in-tree game adoption. Lights start authored black, intensity zero and off.
Decay sets their values, alternates a blue point and a warm spot, translates and
turns/tilts their scaled parent, and rotates the sun. After three seconds the
ready goal restores the carrier and leaves all lights on, or off if the Camera's
exported `lit` is false. The goal test opens the real project, compiles the script
and steps Session to both goals, checking intermediate world light data, entity
activity, the sun, and cube/inline/GLB extraction. Native/browser phase captures
and final on/off pairs exercise the script-driven rendering; editor Play uses the
same Session. This is separate from day/night environment control and game proof.


The local validation includes 1,936 tests across the affected crates and editor,
warning-denied workspace Clippy, a workspace WASM check and typed script preflight.
Native phase captures add 7,568 red pixels and remove 61,462 blue pixels;
browser phases add 5,065 red pixels and remove 71,641 blue pixels. Final lit/off
pairs brighten 91,624 native and 91,020 browser pixels. The browser fetches all six
assets, reaches the goal and reports no runtime or GPU errors. Native editor
Play reaches both exported goals, and Stop/save restores all 13 authored entities
and their black, zero-intensity, disabled lights while retaining the edited `lit`
property. The original 300-prop browser workload and its shadow comparison also
pass (2,088 darkened pixels). Fog/post environment controls and in-tree game
adoption remain open. Day/Night Lab now exercises dynamic sun-shadow direction
and a project clock; see `daynight.md`.

Lighting Lab now also exercises runtime ambient/background transitions; see
[`runtime-environment.md`](runtime-environment.md) for that separate slice.
