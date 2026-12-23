//! Prose for drawing what a script thinks it is doing.

use super::{TypeEntry, call};

pub(super) const TYPES: &[TypeEntry] = &[TypeEntry {
    name: "Debug",
    text: "Lines over the game that show what a script is thinking, such as where an enemy looks or how far a blast reaches. They are drawn over everything, for one step: call it every frame to keep one. They show in the editor's Play and in the `sindri` command's pictures, and never in an exported game.",
    members: &[
        call(
            "line",
            &["from", "to", "color"],
            "Draws a line between two world points (Vec2): `Debug.line(Vec2(0.0, 0.0), Vec2(3.0, 1.0), Color(1.0, 0.0, 0.0, 1.0));`.",
        ),
        call(
            "line3d",
            &["from", "to", "color"],
            "Draws a line between two world points (Vec3) in a 3D scene.",
        ),
        call(
            "circle",
            &["center", "radius", "color"],
            "Draws a circle around a world point (Vec2), such as how near is near enough.",
        ),
    ],
}];
