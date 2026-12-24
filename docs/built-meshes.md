# Meshes scripts build

A model file is made before the game starts. Some shapes cannot be: a town that
grows along a street the player drew, a road, a cave. A Decay script describes
those with `Mesh.*`, and they are drawn as imported models are: lit, fogged,
culled by their bounds, and casting shadows.

## Building one

`Mesh.begin()` starts a mesh, the shape calls add to it, and
`Mesh.finish(entity)` gives it to an entity in place of any it had. The old one
is drawn until then. All of it happens inside one script function: the mesh
being built is shared, and another script's `Mesh.begin()` drops it.

- **Places** are in the entity's own space, so moving the entity moves the mesh.
- **Colors are linear**, like every color the renderer takes. A color picked
  from a screen is sRGB and looks washed out unless it is converted first.
- **Faces are flat**, and show from the side their corners run counterclockwise
  on. A `sindri.material` that is double-sided shows both.
- **`box`** is measured in a frame: how far along, how far up, and how far out
  from an origin. Out is towards someone looking at it with `along` running to
  their right, so a window is the same numbers on a wall that faces any way.
- **`lathe`** turns a profile of radius and height round an upright line, listed
  from the bottom up. A radius of 0 closes it to a point.
- **`glow`** in `Mesh.paint` marks what gives off light, and
  `Mesh.glow(entity, color, strength)` says how much. Dusk can light every
  window in a town without building anything.

## What owns it

`sindri_scene::BuiltMeshes` holds them beside the world, by entity, as
`Effects2d` holds flecks. They are derived by scripts, so they are never saved
into a scene, and one goes when its entity does. A checkpoint carries them. A
host that draws passes them to extraction with `SceneRuntime::with_meshes`; one
that does not leaves them out, and `Mesh.begin` then fails and says so.

Each finished mesh is an immutable `RenderModel`, uploaded once when it is first
drawn. Building again makes a new one, and the renderer lets the old buffers go.

## Cost

A call costs a script far more than the triangles it asks for, which is why the
shapes are whole ones. Prefer `box` to six quads. A mesh holds at most 100,000
triangles, and each one is a draw of its own: many tiny meshes cost more to draw
than a few middling ones, and one enormous one cannot be culled in parts and is
slow to rebuild. Give a mesh to each piece that changes on its own.

## Not here yet

Texture coordinates, smooth normals, collision, and a preview in the editor
outside Play.
