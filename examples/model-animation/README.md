# Model Animation Lab

A feature example of a rigged GLB playing its own clips. Walk, run and jump the
hiker over the log to a friend, who waves back.
Pages publishes it at `https://sindri.vardir.no/examples/model-animation/`.

Run `cargo run -p sindri-player -- examples/model-animation`, or open it in the
editor. WASD moves, Shift runs and Space jumps.

- `hiker` is the physics character. Its child, `hiker-body`, is the model: it
  only turns and plays.
- `walk.decay` says which clip suits what the hiker is doing, every step.
  `Animation.play` does nothing while that clip already plays, and otherwise
  blends into it over the component's `fade`. The jump uses `Animation.fade_to`
  with a shorter time.
- The friend uses the same model file and plays its own clips. `wave` is listed
  under `once`, so the script can ask `Animation.is_finished`.

Select either figure in the editor to see its clip play in the Scene view, and
pick another clip in the inspector.

`models/generate.py` writes `hiker.glb` using only Python's standard library:
11 bones and the clips `idle`, `walk`, `run`, `jump` and `wave`. The model faces
+Z, as glTF characters do, so the script measures its yaw from there. The walk
and run clips are timed to the script's `walk_speed` and `run_speed`; change one
and the feet slide until `Animation.set_speed` or the clip follows.

```sh
cargo test -p sindri-runtime --all-features --test a_model_animation_project_plays
```

plays it to the friend's wave with ordinary keys, and
`scripts/browser/model-animation.mjs` does the same in Chromium.
