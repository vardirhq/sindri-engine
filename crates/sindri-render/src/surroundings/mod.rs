//! What a surface has round it to reflect: the sky, and the rooms in it.
//!
//! Every light here arrives from somewhere, so a metal wall with nothing to
//! mirror draws black but for the lamps' own glints. A sky picture, and one
//! picture for each room, are what it mirrors instead: each is blurred once
//! into a set of ever rougher copies, and a surface reads the copy its
//! roughness asks for, and the softest one for the light it scatters.

mod gpu;

pub(crate) use gpu::SurroundingsGpu;

use crate::TextureId;

/// How many rooms one frame reflects.
pub const MAX_ROOM_REFLECTIONS: usize = 7;

/// A picture of everything far away, all the way round.
///
/// Equirectangular: twice as wide as it is high, with the middle facing -Z,
/// the right half towards +X, and the top edge straight up.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sky {
    pub texture: TextureId,
    /// What the picture's white is worth, as light.
    pub intensity: f32,
    /// How far the picture is turned about the vertical, in radians.
    pub turn: f32,
    /// Drawn behind the world, rather than only reflected in it.
    pub visible: bool,
}

/// What one box of the world has round it, pictured from its middle the way a
/// [`Sky`] is, and reflected by whatever stands inside it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RoomReflection {
    pub texture: TextureId,
    pub center: [f32; 3],
    /// Width, height and depth, along the world's axes.
    pub size: [f32; 3],
    pub intensity: f32,
    /// How far in from its faces the room gives way to what is outside it.
    pub fade: f32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Surroundings {
    pub sky: Option<Sky>,
    /// Later rooms are reflected over earlier ones where they overlap.
    pub rooms: Vec<RoomReflection>,
}
