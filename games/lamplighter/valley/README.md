# Adding a Bellwater light trail

Edit [routes.json](routes.json). Run these commands from the repository root.

```sh
python3 games/lamplighter/valley/build.py
python3 games/lamplighter/valley/build.py --check
```

Commit the JSON and the updated `games/lamplighter/assets/valley.scene` together.
Python 3.10+ is only needed for authoring. The game reads the scene directly.

## Copy a route

To continue from the waterfall to the cottage, append this object to the
array after the existing falls entry. Put a comma between the two entries.

```json
{"id": "orchard", "from": "falls", "to": [-6, 4]}
```

- Give each lamp a unique lowercase `id`. Digits and hyphens are allowed.
- Set `from` to `willow-star` or an earlier lamp ID. Reuse the same source
  for a fork. A lit lamp starts every outgoing trail.
- Set `to` to [x, y] on walkable ground. Positive X goes east, positive Y
  goes north. For bends, add `"via": [[x, y], [x, y]]` in walking order.
- Walk up to the source, follow the blue lights, and approach within
  1.4 units of the new lamp. It stays lit until the session ends.
  The incoming trail fades and the next one appears.

## Where to put things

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

To cross the brook on the way to the south path, use both ends of a
bridge as bends, for example `"via": [[-9, 4], [-9, -1]]`.
The builder checks the banks and terraces. Inspect sightlines in Play,
especially behind trees. New terrain or bridges also need voxel edits,
movement bounds in `assets/valley/keeper.decay` and matching checks in
`build.py`. The builder only places lights on existing ground.

The builder owns scene IDs beginning with `route-`. It copies the brass
lamp from `waylamp-0` without the cabin control tag. The shared scripts
are `assets/valley/beacon.decay` and `guide.decay`. Keep the scene's
one-line entity layout. The builder stops if the editor reformats it.

## Add a decoration

Append an entry to [catalog.json](catalog.json). For example, this entry
uses an existing sprite as a second garden flower.

```json
{"id":"bluebells", "name":"Bluebells", "texture":"valley/grove.png#flowers", "where":"garden", "size":1.5, "width":1, "offset":-0.125}
```

Run from the repository root and commit the generated prefab, scene and
catalogue section of `assets/valley/decor.decay` with the JSON.

```sh
python3 games/lamplighter/valley/catalog.py
python3 games/lamplighter/valley/catalog.py --check
```

- Keep `id` stable across updates. Saves use it even if the list is reordered.
  Use lowercase letters, digits and underscores, starting with a letter.
- `texture` defaults to the matching frame of `valley/home.png`. Other
  paths are relative to `assets`. Use square art with a centered pivot.
- `where` is `garden`, `cabin` or `both`. `size` controls art in world units.
  `width` reserves a one- or two-cell square. `offset` lifts an upright image
  by a fraction of its size to position its feet.
- `turn` defaults to `mirror` for upright sprites. Choose `ground` for quarter
  turns on the floor or `fence` for an upright rail with diagonal turns.
- `solid` adds a walking obstacle at the base. `light` emits warm light.
  Both default to false. Keep floor items walkable.
- The generator owns the `build-` scene IDs and `assets/valley/<id>.prefab`.
  Keep them separate from manually authored objects.
