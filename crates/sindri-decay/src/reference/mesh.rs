//! Prose for building meshes while the game runs.

use super::{TypeEntry, call};

pub(super) const TYPES: &[TypeEntry] = &[TypeEntry {
    name: "Mesh",
    text: "Builds a 3D mesh while the game runs, for shapes no model file could hold in advance: a town that grows along the street the player draws, a road, a cave. `Mesh.begin()`, add shapes, then `Mesh.finish(entity)`, all in one go. Places are in the entity's own space, colors are linear, faces are flat, and a face shows from the side its corners run counterclockwise on. The entity needs no component, and a `sindri.material` on it applies as it would to a model. The mesh is runtime state: it is not saved with the scene and goes when the entity does.",
    members: &[
        call(
            "begin",
            &[],
            "Starts a new mesh. One begun and never finished is dropped.",
        ),
        call(
            "paint",
            &["color", "glow"],
            "The color of the shapes added next, and how much they glow: 0 for a surface that only catches light, 1 for a lit window. See `Mesh.glow`.",
        ),
        call("triangle", &["a", "b", "c"], "Adds a triangle."),
        call(
            "quad",
            &["a", "b", "c", "d"],
            "Adds a four-cornered face, its corners in order round the edge.",
        ),
        call(
            "shaded_quad",
            &[
                "a", "b", "c", "d", "shade_a", "shade_b", "shade_c", "shade_d",
            ],
            "Adds a face whose color is multiplied by a brightness at each corner, such as a wall that darkens towards the ground.",
        ),
        call(
            "box",
            &["origin", "along", "up", "from", "to"],
            "Adds a box between two corners. Each corner is a Vec3 of how far along, how far up, and how far out from `origin`, where out is towards someone looking at it with `along` running to their right. For window frames, doors and beams on a wall that faces any way.",
        ),
        call(
            "lathe",
            &["base", "profile", "sides"],
            "Adds a shape turned round an upright line at `base`: a post, a bowl, a cone, a tree. `profile` is a list of Vec2, each a radius and a height, from the bottom up. A radius of 0 closes it to a point.",
        ),
        call(
            "finish",
            &["entity"],
            "Gives the entity the mesh, in place of any it had. Gives back how many triangles it holds.",
        ),
        call(
            "glow",
            &["entity", "color", "strength"],
            "The light an entity's glowing paint gives off, such as warm windows after dark. Changes without building the mesh again. White at strength 1 until it is set. Gives back whether the entity has a mesh.",
        ),
        call(
            "remove",
            &["entity"],
            "Takes an entity's mesh away. Gives back whether it had one.",
        ),
    ],
}];
