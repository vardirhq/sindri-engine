# Extending Bellwater Hollow

The valley uses three JSON files for authoring.

- **Cliffs and falls** from [terrain.json](terrain.json), by `terrain.py`
- **Light trails** from [routes.json](routes.json), by `build.py`
- **Decorations** from [catalog.json](catalog.json), by `catalog.py`

Edit the JSON, run the generator, then verify. Commit the JSON together with
everything the generator changed. Python 3.10+ is only needed for authoring;
the game reads the generated files directly. Run all commands from the
repository root.

## Verify a change

CI runs the first three commands, and the game tests, on every pull request
that touches Lamplighter. Run them before pushing.

```sh
python3 games/lamplighter/valley/test_valley.py      # the generators' own tests
python3 games/lamplighter/valley/build.py --check    # trails match routes.json
python3 games/lamplighter/valley/catalog.py --check  # decor matches catalog.json
python3 games/lamplighter/valley/terrain.py --check  # stone models and falls
cargo run -q -p sindri-cli -- project check games/lamplighter
cargo test -p lamplighter --test bellwater --test decor
```

`sindri project check` validates the scene, prefabs and every Decay script
against the engine. To try the result, play it headless with scripted input:

```sh
cargo run -q -p sindri-cli -- play run games/lamplighter \
  --steps "wait:0.5 hold:D wait:2 release:D expect:keeper.x>3" --track keeper
```

The report lists where `keeper` ended up, what scripts printed or failed, and
whether each `expect:` step passed. On a machine with a GPU, add a `shot` step
and `--shots DIR` to save pictures. `sindri play run --help` lists every step.

## Layout and the editor

The generators replace only the entities they own and keep every other
entity's text exactly as it is. They work on Bellwater's one-entity-per-line
layout and on the indented layout the editor saves, so opening and saving
`valley.scene` in the editor never breaks them. `--check` compares content, not
formatting or entity order.

| Generator | Owns scene IDs | Also writes |
| --- | --- | --- |
| `terrain.py` | `stone-*` | `assets/valley/<shape>.glb` |
| `build.py` | `route-*` | nothing else |
| `catalog.py` | `build-*` | `assets/valley/<id>.prefab`, the catalogue block of `assets/valley/decor.decay` |

Never edit those by hand: the next run replaces them and CI rejects the drift.

## Reshape the cliffs and falls

Edit `terrain.json`, then run `python3 games/lamplighter/valley/terrain.py`.
The models sit on the voxel terrain. These edits leave the walkable bounds,
bridge crossings and light trail destinations in place.

- In `falls`, try changing Willow's `width` to 1.5 and `speed` to 1.2.
  The lip, side rocks, water and ripples move together along the brook
  when you change `x`. Use a unique lowercase letter name for each fall.
  Width runs up to 4, height from 0.4 to 2.5 and speed up to 3.
- Each row of `outcrops` is `[shape, x, y, z, scale, yawDegrees]`.
  Copy a row to add an outcrop. Positive Y points north and Z points up.
- Each shape in `rocks` has a repeatable `seed`, `moss` from 0 to 1 and
  slabs of `[centerX, centerY, baseZ, width, depth, height]`. Copy a recipe
  under a new lowercase name to vary one ledge independently. Keep the
  shelf, skerry and spire recipes for the falls and hammer menu.
- `palette` tints the stone layers and moss. The upper half of
  `slate-moss.png` supplies stone detail and the lower half supplies moss.

## Add a light trail

To continue from the waterfall to the cottage, append this object to the
array in `routes.json`, after the existing falls entry:

```json
{"id": "orchard", "from": "falls", "to": [-6, 4]}
```

```sh
python3 games/lamplighter/valley/build.py
```

- Give each lamp a unique lowercase `id`. Digits and hyphens are allowed.
- Set `from` to `willow-star` or an earlier lamp ID. Reuse the same source
  for a fork. A lit lamp starts every outgoing trail.
- Set `to` to [x, y] on walkable ground. Positive X goes east, positive Y
  goes north. For bends, add `"via": [[x, y], [x, y]]` in walking order.
- In play, walk up to the source, follow the blue lights, and approach within
  1.4 units of the new lamp. It stays lit until the session ends. The incoming
  trail fades and the next one appears.

### Where to put things

| Place | XY |
| --- | --- |
| Start | [-3, -3.2] |
| South path | Y around -3.5 |
| West bridge | X -9 from Y -0.15 to 3.15 |
| East bridge | X 20 from Y -0.15 to 3.15 |
| North path | Y 4 |
| Willow shrine approach | [20, 4] |
| Waterfall lamp | [3.5, 4] |
| Cottage door | [-9, 6.65] |

To cross the brook on the way to the south path, use both ends of a bridge as
bends, for example `"via": [[-9, 4], [-9, -1]]`.

`build.py` rejects a trail that leaves walkable ground and names the point
where it is blocked. It reads the walking limits from the constants at the top
of `assets/valley/keeper.decay`, the same ones that stop the Keeper, so the two
cannot disagree. New terrain or bridges need voxel edits and new values for
those constants; a new kind of obstacle also needs the same rule in
`walkable()` in `build.py`. Inspect sightlines in play, especially behind trees.

Each lamp is a copy of the scene's `waylamp-0` without its cabin control tag.
The shared scripts are `assets/valley/beacon.decay` and `guide.decay`.

## Add a decoration

Append an entry to `catalog.json`. This one uses an existing sprite as a
second garden flower:

```json
{"id": "bluebells", "name": "Bluebells", "texture": "valley/grove.png#flowers", "where": "garden", "size": 1.5, "width": 1, "offset": -0.125}
```

```sh
python3 games/lamplighter/valley/catalog.py
```

Required fields:

- `id` stays stable across updates; saves use it even if the list is
  reordered. Lowercase letters, digits and underscores, starting with a letter.
- `name` is the title shown in the build toolbar.
- `where` is `garden`, `cabin` or `both`.
- `size` is the art's size in world units.
- `width` reserves a `1`- or `2`-cell square.

Optional fields:

- `texture` defaults to the frame of `valley/home.png` named after the `id`.
  Other paths are relative to `assets`; a `#frame` must exist in the image's
  `.sheet`. Use square art with a centered pivot.
- For 3D pieces use `"turn": "ground"` and either `"model": "valley/shelf.glb"`
  or `"cascade": true`. For these pieces `texture` supplies the toolbar icon.
  Run the terrain generator first if you added a new rock recipe.
- `offset` lifts an upright image by a fraction of its size to place its feet.
- `turn` is `mirror` (default) for upright sprites, `ground` for quarter turns
  on the floor, or `fence` for an upright rail with diagonal turns.
- `solid` adds a walking obstacle at the base. `light` emits warm light.
  Both default to false. Keep floor items walkable.

`catalog.py` stops with a message naming the entry and the field to fix.
