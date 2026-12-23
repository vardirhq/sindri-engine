# Realistic light

What makes a surface look photographed is mostly what it reflects. Everything
here is off until a scene asks for it, so a game that asks for none of it draws
exactly as it did.

## What surfaces reflect

`sindri.sky` names an equirectangular picture of everything far away: twice as
wide as it is high, its middle facing -Z and its right half towards +X. It is
drawn behind the world, and every 3D surface is lit by it: a matte one from the
half of it that it faces, a polished one from the direction it mirrors.
`intensity` is what the picture's white is worth, and with `visible` off the sky
is only reflected. The entity's turn about the vertical turns the sky.

`sindri.room_reflection` does the same for what stands inside a box. The box is
centered on its entity, lies along the world's axes and is `size` across; its
picture is taken from the middle, laid out as a sky's is. Reflections are bent
to the box, so a lamp's gleam on a floor sits under the lamp. The choice is made
per pixel, so one model can run from a cabin out into space, and `fade` is how
far in from the walls the room gives way to what is outside it. A frame carries
up to seven rooms, the nearest to the camera; where they overlap the smaller one
counts.

These add to `ambient_color`, so a scene that uses them usually wants
`ambient_intensity` near zero. The pictures are ordinary PNG or JPEG files. One
taken from a renderer looks right when it is exposed so that its lamps are white
and `intensity` brings it back to the level it was rendered at.

Each picture is resampled to 512 by 256 and blurred on the GPU into six levels
of roughness when it first appears; nothing is recomputed after that unless the
set of pictures changes.

## Light brighter than white

`post_process.hdr` keeps the world in 16-bit light until the tone curve. Without
it every surface is clipped at white as it is drawn, so a lamp and a white wall
beside it are the same. With it, exposure and `tone_mapping` have something
to roll off, bloom picks out what is really bright, and slow gradients are
dithered instead of banding.

`tone_mapping: "agx"` is the curve to start from here. Like film, it takes a
bright color toward white and leaves its hue where it is, where `"aces"` pushes
it to the nearest primary. It is soft on its own: `contrast` around 1.3 and
`saturation` around 1.2 bring it back. In an `hdr` world contrast bends light
about middle grey, so it deepens shadows without cutting them to black.

## Closed corners

`ambient_occlusion.screen_space` darkens the places light cannot easily reach,
from the depth the camera sees. `radius` is how far, in world units, a surface
darkens what is beside it; `strength` is the same one voxel worlds use. It is
worked out at half size and fades out with distance.

A model's own occlusion texture (the red channel, as glTF packs it) does the
same for detail too small for the screen, and a model's emissive texture lights
part of a surface, such as a display. In an `hdr` world a model's
`KHR_materials_emissive_strength` makes a lamp brighter than white, so it blooms
and stays bright under a dark exposure.

## Edges

`post_process.antialias` smooths the finished world picture's edges (FXAA). In
an `hdr` world it also draws four samples a pixel (4x MSAA), which is what keeps
a railing, a wire or a bevel thinner than a pixel a line instead of a row of
dots. The four are weighed by how they will look, so a lamp's edge is smooth too.
`shadows.softness` spreads a shadow's edge over that many texels of the map;
zero keeps it crisp. It applies to the sun and to the shadowed spotlight.

## Costs and limits

- The surroundings are one 512 by 256 array with a layer per picture, about
  1.4 MB each, and five more texture reads per lit pixel.
- `hdr` doubles the memory of the world's color target. `antialias` with it adds
  48 bytes a pixel for the samples, about 95 MB at 1080p. Occlusion and
  antialiasing are full-screen passes: leave them off for phones that struggle.
- A device the browser player finds cannot keep up loses the four samples a
  pixel and keeps the smoothed edges (`LightingQuality::Reduced`), and so does a
  game whose player chose `"low"`, which goes without screen-space occlusion too.
- Pictures are taken once. A light that changes in play does not change what a
  room reflects.
- Shadows are still one map for the sun and one for a spotlight; there are no
  cascades.
- Decay cannot change these fields yet.

`crates/sindri-gpu/tests/realistic_world.rs` proves each part on a GPU, and
[DRIFT](https://github.com/sindri-games/drift) is being rebuilt on them.
