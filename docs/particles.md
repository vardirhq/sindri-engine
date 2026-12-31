# Particles

`sindri.particles` is an emitter: while it plays it keeps throwing particles
from where its entity stands. Its particles are flecks in the same pool a
`sindri.effect.burst` throws into (`docs/effect-scaling.md`), so they cost what
flecks cost: no entities, no components, nothing a script can hold and nothing
that is ever in anything's way, though they can land on the ground. They draw like world sprites, through the same batching, and
2D lighting reaches them.

## Fields

| Field | Meaning | Default |
| --- | --- | --- |
| `playing` | Whether it is emitting | `true` |
| `texture` | The image every particle draws; one batch for the emitter | — |
| `frames` | Named sprites of the texture's sheet, for particles of more than one picture; empty, each draws the whole image | `[]` |
| `frame_order` | `life`: a particle goes through the frames once as it lives. `random`: each keeps one, picked as it is thrown | `life` |
| `rate` | Particles a second while playing | `10` |
| `max` | The most of its particles alive at once | `200` |
| `lifetime`, `lifetime_spread` | Seconds each lives, varied by that fraction of itself | `1`, `0.2` |
| `speed`, `speed_spread` | World units a second, varied likewise | `2`, `0.3` |
| `direction` | Degrees they leave in: 0 right, 90 up | `90` |
| `spread` | How wide a cone round `direction`, in degrees; 360 is every way | `30` |
| `shape` | Where they start: `point`, `circle` (inside), `box`, `ring` (on the edge) | `point` |
| `offset` | Where the shape sits from the entity: a runner's feet, not its middle | `[0, 0]` |
| `shape_size` | The shape's width and height; a circle or ring reads the width | `[1, 1]` |
| `gravity` | Added to each particle's velocity every second | `[0, 0]` |
| `drag` | How much of its speed a particle loses each second | `0` |
| `size`, `size_end` | Its size when thrown and when it dies, blended over its life | `0.1`, `0.1` |
| `size_spread` | Both sizes varied by that fraction of themselves | `0` |
| `colors` | Colors evenly spaced over a particle's life, blended between: two is a fade, three a flare that cools | white to clear |
| `random_rotation` | Whether each starts turned a random way | `false` |
| `spin` | Degrees a second it turns | `0` |
| `space` | `world`: particles stay where thrown (a trail). `local`: they move with the emitter (a halo) | `world` |
| `layer` | The sprite layer they draw on | `0` |
| `glow` | Whether they give their own light: drawn at their own colour however dark the scene, as fireflies and embers are. Off, 2D lights light them like everything else | `false` |
| `blend` | `over`: drawn over what is behind. `add`: added to it, as light is, so many together are brighter; unlit whatever `glow` says | `over` |
| `per_distance` | Particles for every world unit the emitter moves, on top of `rate`: footprints, a wake, the dust a wheel kicks up, laid as far apart however fast it goes. Standing still throws none of these | `0` |
| `wind` | How fast the air carries them, in world units a second, on top of how they were thrown; `drag` does not wear it off | `[0, 0]` |
| `turbulence` | How fast the air swirls, in world units a second | `0` |
| `turbulence_scale` | How wide one swirl is, in world units | `2` |
| `turbulence_speed` | How many times a second the swirls become others | `0.2` |
| `landing` | On solid ground: `through`, `settle` (lies there until its life is over), `bounce`, `vanish` | `through` |
| `bounce` | The share of its speed one keeps when it bounces | `0.4` |
| `land_on` | The collision layers they land on, as a mask | every layer |
| `trail` | Seconds of its own path a particle is drawn along: a streak behind a spark, longer the faster it goes | `0` |

An emitter owes `rate` times each step's length and throws the whole particles
of it, carrying the remainder, so a rate of 2.5 a second really is 2.5 a second
at any frame rate. An emitter whose numbers cannot be used (a lifetime of zero,
a negative size, anything not finite) throws nothing, and the step reports it
naming the field.

## Which to reach for

- **A puff that falls apart**: draw it as four to eight sprites on one sheet and
  name them in `frames`. With `random_rotation` and `size_spread` no two look
  alike.
- **Smoke, embers, snow in the air**: `turbulence`. The air is one field for the
  whole pool, not a push on each particle, so neighbours go the same way and a
  cloud rolls rather than scatters. A scale near the size of the cloud curls it;
  a much larger one only sways it.
- **Sparks**: `trail` of a twentieth of a second, `gravity`, `landing: bounce`
  and `blend: add`. The picture is stretched along the way it goes with its
  front where the particle is, so one drawn with a tail on its left keeps it.
- **Fire**: `blend: add`, with colors that go from bright to a dark red.

## Landing

A particle that lands asks the scene's 2D physics what is in its way, one ray a
step, until it lies still. The others ask nothing. It lands on solid colliders
of bodies that never move, on one of its `land_on` layers, and on a one-way
platform from the side that holds. Characters, doors and lifts are passed
through: it could not follow them. It lies on its edge, not half sunk in, and
stays put if what it lies on is taken away. The editor's Scene view runs no
physics, so there it falls through; Particle Lab has a floor to try it on.

## Determinism

Particles draw their directions, speeds, lifetimes and starting places from the
effect pool's own random stream, never the run's. Turning an emitter up cannot
change which enemies spawn, and a seeded run is the same run however much dust
it kicked up.

## In Decay

| Call | |
| --- | --- |
| `Effects.play(entity)` | Starts the entity's emitter (writes `playing`) |
| `Effects.stop(entity)` | Stops it; particles already out live out their life |
| `Effects.emit(entity, count)` | Throws that many at once, whether or not it plays: dust on landing |

## In the editor

Add Component offers Particles. While nothing is playing, the selected emitter
runs in the Scene view, and only that one: a scene full of chimneys would
otherwise smoke the whole time anyone edited it. Selecting something else starts
from nothing.

## Limits

One texture per emitter, though it may be a sheet. No sub-emitters. A trail is
straight, along the way the particle is going, not along a curve it has flown.
Particles do not land on anything in 3D physics. A pool holds 8,192 flecks and particles
together; past that the oldest go first and the overflow is counted.

## Proof

Dusk Road: every coin sparkles from `prefabs/coin.prefab`, and the hero
trails dust while it runs and puffs on a hard landing, switched by
`scripts/hero.decay`. [`sparkle_and_dust.rs`](https://github.com/sindri-games/tinderfoot/blob/ab63ecc/tests/sparkle_and_dust.rs) checks both. Tinderfoot's snow, embers and paw dust are emitters too. Low Tide's treads throw
dust and its engine smokes while the crawler drives, and a swimmer and a diver
throw spray and bubbles ([`tests/the_basin_is_lit.rs`](https://github.com/sindri-games/low-tide/blob/main/tests/the_basin_is_lit.rs) in `sindri-games/low-tide`).

## Particle Lab

Particle Lab is an editor window and a browser tool. The preview advances the
same `Effects2d` emitter simulation as a game, using the live values in the
form. Eight starter presets, a pause control, bursts, and background colors help
with exploration. The browser copies or downloads a `sindri.particles`
component as JSON and can reload pasted component JSON. In the editor, select an entity with a Particles component,
open Particle Lab and use Apply to write a validated component in one undoable
edit. A changed selection prevents accidentally applying to a different entity.

The editor loads the selected emitter’s project texture when available. Drop an image onto the preview, or use the browser image picker, to preview another texture on rotating particles. Without an
image, the preview uses circles. It does not reproduce scene lighting, so check
the final look in the Scene view. A texture reference must name an image in the
project; preset selection preserves the current reference. A sheet's
frames are named there but not previewed: the whole image is shown. The emitter has the
same limits as the rest of the engine, described above.
