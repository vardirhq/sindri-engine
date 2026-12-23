# Screenshots

Every image here is produced by a capture binary in this repository rather than
by a screen grab, so it can be regenerated after a change instead of slowly
drifting away from what the engine actually draws.

Run all of these from the repository root.

## The editor

Needs a display; `xvfb-run` provides one on a machine without.

```
xvfb-run --auto-servernum --server-args="-screen 0 1600x1200x24" \
  ./scripts/capture-editor.sh site/screenshots/editor-cube-scene.png

xvfb-run --auto-servernum --server-args="-screen 0 1600x1200x24" \
  ./scripts/capture-editor.sh target/editor.png ../fighting/assets/fighter.scene
convert target/editor.png -strip -interlace Plane -quality 88 \
  site/screenshots/editor-fighting-scene.jpg
```

The second argument is the scene to open. `editor-fighting-scene.jpg` uses it to
photograph the editor holding a whole game, from a checkout of
[sindri-games/fighting](https://github.com/sindri-games/fighting), rather than
the two-cube demo, because that is what the editor is for.

## The games

The games in [sindri-games](https://github.com/sindri-games) are photographed
by one script, which plays each to a moment worth showing. Check the games out
side by side, then:

```
scripts/capture-games.sh ../            # every game
scripts/capture-games.sh ../ causeway   # one of them
```

Retake a game's picture when its look changes: its play page always runs its
latest deployment, and a picture of last month's game misleads. `low-tide.jpg`
is older than the script and is not in it yet.

The renderer's picture is the cube example's:

```
cargo run -p sindri-cube --bin capture -- site/screenshots/scene-frame-pipeline.png
```

## The play pages' posters

The feature examples are photographed by `project-capture`, at 1440x900, so a page's poster is what its game draws.
`voxel-lab.jpg` is resized to 1200x750 JPEG, because as a
PNG its terrain is over a megabyte.

```
C="cargo run --release -p sindri-capture --bin project-capture --"
for p in examples/tween examples/camera examples/spatial \
  examples/physics examples/input examples/audio examples/sprite-shaders \
  examples/sprite-masks examples/ui examples/transform examples/orbit \
  examples/character3d examples/model-collision examples/lighting3d \
  games/voxel-lab; do
  $C $p site/screenshots/$(basename $p).png 1440 900 wait:3
done
$C examples/model-animation site/screenshots/model-animation.png 1440 900 \
  hold:ShiftLeft hold:D wait:0.55 hold:Space wait:0.3
$C examples/sequence site/screenshots/sequence.png 1440 900 wait:2.2
$C examples/daynight site/screenshots/daynight.png 1440 900 wait:6.3
convert site/screenshots/voxel-lab.png -resize 1200x750 -quality 82 site/screenshots/voxel-lab.jpg
```

On a machine without a GPU, Mesa's
software Vulkan driver (`mesa-vulkan-drivers`) is enough to run these.

## The two without a capture binary

Shapes Lab is assets and tests with no crate of its own, and Weave POC's
crate has no capture binary, so these two are photographed the way CI already
runs a project in a browser. Export the project, then point the smoke at it:

```
cargo run -p sindri-export --bin sindri-export -- \
  games/shapes-lab target/dist/shapes-lab --base /sindri-engine/
cp -R crates/sindri-player/pkg/. target/dist/shapes-lab/pkg/
SINDRI_EXPECT_ASSETS=1 SINDRI_BASE_PATH=/sindri-engine/ \
  SINDRI_VIEWPORT_WIDTH=1440 SINDRI_VIEWPORT_HEIGHT=900 \
  node scripts/browser/smoke.mjs target/dist/shapes-lab \
  site/screenshots/shapes-lab.png
```

The same two commands with `weave-poc` produce `weave-poc.png`. Both need
`crates/sindri-player/pkg` built first (`wasm-pack build crates/sindri-player --target web --out-dir pkg`).

The phone-shaped captures are 390x844 because that is the viewport
`it_fits_a_phone` holds the game to; they are the same game at the size the
layout is actually asserted against.

## What is deliberately not here

A screenshot of the browser build. The games render identically in a browser and
natively — that is the point of one renderer — so a browser capture would show
the same pixels with more machinery behind it. What a browser capture is good
for is proving that claim, and that belongs in a test rather than on a page.

## The Sound Lab

`sound-lab.png` is the browser Sound Lab on its effects designer, taken by the
same smoke test Pages runs, from a wasm-pack build of `tools/sindri-chiptune`:

```
wasm-pack build tools/sindri-chiptune --target web --release --out-dir pkg
mkdir -p target/sound-lab && cp tools/sindri-chiptune/web/index.html target/sound-lab/
cp -R tools/sindri-chiptune/pkg target/sound-lab/
node scripts/browser/sound-lab.mjs target/sound-lab target/sound-lab-captures
cp target/sound-lab-captures/sound-lab-desktop-sfx.png site/screenshots/sound-lab.png
```

## The Sprite Baker

`isometric-baker.png` is the browser Sprite Baker on its first example, taken by the
smoke test that checks the page works.

```
node tools/isometric-baker/web/build.mjs target/baker
node scripts/browser/baker.mjs target/baker target/baker-captures
cp target/baker-captures/baker-desktop.png site/screenshots/isometric-baker.png
```

## The phone editor

`phone-selected.png`, `phone-inspector.png` and `phone-decay-steps.png` are the
Android editor's design screens (`19-selected`, `20e-inspector-engine` and
`22d-behaviour-nodes`, now `22d-behaviour-steps`), rendered by its Robolectric tests:

```
cd mobile/android && ./gradlew :app:recordRoborazziDebug --tests 'dev.sindri.mobile.DesignScreens'
```

They land in `mobile/android/app/build/outputs/roborazzi/`.
