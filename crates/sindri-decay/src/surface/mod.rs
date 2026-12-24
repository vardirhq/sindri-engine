//! The one description of what a script can reach.
//!
//! Two things need this and they must never disagree. The **analyzer** needs
//! types, so `this.transfrom.position.x` is a compile error and an editor can
//! one day complete after a dot. The **host** needs accessors, so the same path
//! reaches a real transform at runtime. Written twice, they drift: a path the
//! analyzer accepts and the host does not is a clean compile followed by
//! `UnknownPath` at frame one, which is the worst of both.
//!
//! So the surface is a tree, written once, and both are derived from it.
//! `the_host_answers_every_path_the_analyzer_accepts` walks the description and
//! asserts the host answers every path in it, so the two cannot be shipped
//! disagreeing even if someone adds a third reader.
//!
//! Widening the surface means adding a node. That is the point: it should be
//! one edit, visible in a diff, and not something that can be half-done. A
//! member goes in `member`, a call goes in `call`, and a new host type gets its
//! name in `names` and a root here.

mod call;
pub(crate) mod character;
pub(crate) mod character3d;
pub(crate) mod contact;
pub(crate) mod debug;
pub(crate) mod environment;
mod gamepad;
pub(crate) mod light;
mod light2d;
pub(crate) mod lighting;
mod maths;
mod member;
pub(crate) mod mesh;
pub(super) mod names;
pub(crate) mod particles;
mod person;
pub(crate) mod physics3d;
pub(crate) mod raycast;
mod sight2d;
mod text;
pub(crate) mod transform;
pub(crate) mod tween;

#[cfg(test)]
mod tests;

pub(crate) use call::{
    ANIMATION_CALLS, AnimationCall, EFFECTS_CALLS, EffectsCall, GAME_CALLS, GRID_CALLS, GameCall,
    GridCall, PHYSICS_CALLS, PRINT, PROFILE_CALLS, PhysicsCall, ProfileCall, RANDOM_CALLS,
    RandomCall, SAVE_CALLS, SCENE_CALLS, SEQUENCE_CALLS, SaveCall, SceneCall, SequenceCall,
    TIME_VALUES, TimeValue, UI_CALLS, UiCall, WORLD_CALLS, WorldCall,
};
pub(crate) use gamepad::{GAMEPAD_QUERIES, GamepadQuery, gamepad_type};
pub(crate) use light2d::LIGHT_2D_MEMBERS;
pub(crate) use maths::{CONSTANTS, FUNCTIONS, HostFunction};
pub(crate) use member::{
    QUAT, QUAT_FIELDS, SHAPE_MEMBERS, SPRITE_MEMBERS, TRANSFORM_MEMBERS, UI_IMAGE_MEMBERS,
};
pub(crate) use names::{
    ACTION, AIM, ANIMATION, CAMERA, EFFECTS, ENTITY, GAME, GAMEPAD, GESTURE, GRAPHICS, GRID, INPUT,
    KEYBOARD, LIGHT_2D, PHYSICS, POINTER, PREFAB, PROFILE, PROFILES, RANDOM, SAVE, SCENE, SEQUENCE,
    SHAPE, SIGHT_2D, SPRITE, STICK, TEXT, TILE_GRID_COMPONENT, TILEMAP_COMPONENT, TIME, TOUCH,
    TRANSFORM, UI, UI_IMAGE, VIEWPORT, WORLD,
};
pub(crate) use person::{
    AIM_VALUES, AimValue, CAMERA_CALLS, CAMERA_VALUES, CameraCall, CameraValue, GESTURE_VALUES,
    GestureValue, INPUT_GROUPS, INPUT_QUERIES, InputQuery, POINTER_QUERIES, POINTER_VALUES,
    PointerQuery, PointerValue, STICK_VALUES, StickValue, TOUCH_CALLS, TOUCH_COUNT, TouchCall,
    VIEWPORT_VALUES, ViewportValue, ungrouped,
};
pub(crate) use sight2d::SIGHT_2D_MEMBERS;
pub(crate) use text::TEXT_MEMBERS;

use serde_json::Value as Json;
use sindri_core::Transform3D;

/// A node in the surface: either a nested type, or a value a script reaches.
pub(crate) enum Node {
    /// A named type with members of its own.
    Group(&'static str, &'static [(&'static str, Node)]),
    /// A number a script can read and write.
    Leaf(Leaf),
    /// A reference to something the host owns.
    ///
    /// Read-only, and deliberately: a script gets to *name* another entity, not
    /// to reassign which entity it is running on. There is no arithmetic on one
    /// and no way to build one, so the only references a script can hold are
    /// ones the host handed it.
    Handle(Handle),
}

impl Node {
    pub(crate) fn is_read_only(&self) -> bool {
        match self {
            Self::Leaf(leaf) => leaf.is_read_only(),
            Self::Group(_, members) => members.iter().all(|(_, node)| node.is_read_only()),
            Self::Handle(_) => false,
        }
    }
}

/// The references the surface offers.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Handle {
    /// The entity this script is running on, so it can be passed to something
    /// that takes an entity — or left on the blackboard for another script.
    Own,
}

/// How the host reaches one value.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Leaf {
    /// One axis of a transform's vector member.
    TransformAxis(Vector, usize),
    /// A scalar member of the transform.
    TransformScalar(Scalar),
    /// One component of the stored parent-relative quaternion.
    TransformRotation(usize),
    Light(light::LightField),
    Environment(environment::EnvironmentField),
    /// A number inside a component's stored JSON payload.
    ///
    /// Reached by pointer rather than through the typed view, because a
    /// component is a `Deserialize`-only view over a payload and the payload is
    /// what gets written back — going through the view would mean rebuilding
    /// and reserializing it, which is how a field the view does not know about
    /// gets dropped.
    Component {
        component: &'static str,
        pointer: &'static [Seg],
    },
}

/// One step into a JSON payload.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Seg {
    Field(&'static str),
    Index(usize),
}

/// A transform member that is three floats.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Vector {
    Position,
    Scale,
    /// Where the entity is in the world, parents folded in. Written, it moves
    /// the entity there by working out the local position that puts it there.
    WorldPosition,
    Forward,
    Right,
    Up,
}

impl Vector {
    pub(crate) const fn is_read_only(self) -> bool {
        matches!(self, Self::Forward | Self::Right | Self::Up)
    }

    /// Whether this reads and writes the world transform rather than the
    /// stored, parent-relative one.
    pub(crate) const fn is_world(self) -> bool {
        matches!(
            self,
            Self::WorldPosition | Self::Forward | Self::Right | Self::Up
        )
    }

    pub(crate) fn get(self, transform: &Transform3D) -> [f32; 3] {
        match self {
            Self::Position | Self::WorldPosition => transform.position,
            Self::Scale => transform.scale,
            Self::Forward => transform.forward(),
            Self::Right => transform.right(),
            Self::Up => transform.up(),
        }
    }

    pub(crate) const fn set(self, transform: &mut Transform3D, value: [f32; 3]) {
        match self {
            Self::Position | Self::WorldPosition => transform.position = value,
            Self::Scale => transform.scale = value,
            Self::Forward | Self::Right | Self::Up => {}
        }
    }
}

/// A transform member that is one float.
///
/// `rotation_z` is the whole turn of a flat thing. `yaw`, `pitch` and `roll`
/// are the whole turn of a solid one, as three angles, so a gameplay script is
/// never asked to assemble a quaternion by hand. Setting one of the three keeps
/// the other two.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Scalar {
    RotationZ,
    Yaw,
    Pitch,
    Roll,
}

impl Scalar {
    pub(crate) fn get(self, transform: &Transform3D) -> f32 {
        match self {
            Self::RotationZ => transform.rotation_z_radians(),
            Self::Yaw => transform.yaw_pitch_roll_radians()[0],
            Self::Pitch => transform.yaw_pitch_roll_radians()[1],
            Self::Roll => transform.yaw_pitch_roll_radians()[2],
        }
    }

    pub(crate) fn set(self, transform: &mut Transform3D, value: f32) {
        let index = match self {
            Self::RotationZ => return transform.set_rotation_z_radians(value),
            Self::Yaw => 0,
            Self::Pitch => 1,
            Self::Roll => 2,
        };
        let mut angles = transform.yaw_pitch_roll_radians();
        angles[index] = value;
        transform.set_yaw_pitch_roll_radians(angles);
    }
}

/// The members a call with a name reaches another part of, and the component
/// each one is: `light2d("halo")` is `sindri.light2d#halo`. See
/// `host/parts.rs` and `docs/object-parts.md`.
pub(crate) const PART_KINDS: &[(&str, &str)] = &[
    ("light2d", names::LIGHT_2D_COMPONENT),
    ("particles", names::PARTICLES_COMPONENT),
];

/// What `this` offers beyond the script's own fields.
pub(crate) const THIS: &[(&str, Node)] = &[
    ("transform", Node::Group(TRANSFORM, TRANSFORM_MEMBERS)),
    ("sprite", Node::Group(SPRITE, SPRITE_MEMBERS)),
    ("ui_image", Node::Group(UI_IMAGE, UI_IMAGE_MEMBERS)),
    ("shape", Node::Group(SHAPE, SHAPE_MEMBERS)),
    (
        "environment",
        Node::Group(environment::ENVIRONMENT, environment::MEMBERS),
    ),
    ("light", Node::Group(light::LIGHT, light::MEMBERS)),
    ("light2d", Node::Group(LIGHT_2D, LIGHT_2D_MEMBERS)),
    (
        "particles",
        Node::Group(names::PARTICLES, particles::MEMBERS),
    ),
    ("sight2d", Node::Group(SIGHT_2D, SIGHT_2D_MEMBERS)),
    ("world_text", Node::Group(TEXT, TEXT_MEMBERS)),
    ("entity", Node::Handle(Handle::Own)),
];

/// What a script reaches *through* a reference.
///
/// The same data members as `this`, and not `entity` itself: `a.entity` would
/// be `a`, which is a path that says nothing. So one entity reaches another's
/// transform and sprite exactly as it reaches its own, which is the property
/// that makes a reference worth having.
pub(crate) const THROUGH_REFERENCE: &[(&str, Node)] = &[
    ("transform", Node::Group(TRANSFORM, TRANSFORM_MEMBERS)),
    ("sprite", Node::Group(SPRITE, SPRITE_MEMBERS)),
    ("ui_image", Node::Group(UI_IMAGE, UI_IMAGE_MEMBERS)),
    ("shape", Node::Group(SHAPE, SHAPE_MEMBERS)),
    (
        "environment",
        Node::Group(environment::ENVIRONMENT, environment::MEMBERS),
    ),
    ("light", Node::Group(light::LIGHT, light::MEMBERS)),
    ("light2d", Node::Group(LIGHT_2D, LIGHT_2D_MEMBERS)),
    (
        "particles",
        Node::Group(names::PARTICLES, particles::MEMBERS),
    ),
    ("sight2d", Node::Group(SIGHT_2D, SIGHT_2D_MEMBERS)),
    ("world_text", Node::Group(TEXT, TEXT_MEMBERS)),
];

/// Finds the leaf a path names, given the path's parts after `this`.
pub(crate) fn leaf(parts: &[&str]) -> Option<Leaf> {
    leaf_in(THIS, parts)
}

/// The same, for a path rooted at a reference rather than at `this`.
pub(crate) fn leaf_through_reference(parts: &[&str]) -> Option<Leaf> {
    leaf_in(THROUGH_REFERENCE, parts)
}

/// The component names of the vector a path names whole — `this.transform.position`
/// rather than `this.transform.position.x` — or `None` when it names something
/// else.
///
/// The host answers such a path by reading or writing each component through
/// the leaves it already has, so a vector is never a second way to reach a
/// number that could disagree with the first.
pub(crate) fn vector_components(
    parts: &[&str],
    through_reference: bool,
) -> Option<&'static [(&'static str, Node)]> {
    let mut members = if through_reference {
        THROUGH_REFERENCE
    } else {
        THIS
    };
    let (last, before) = parts.split_last()?;
    for step in before {
        match &members.iter().find(|(name, _)| name == step)?.1 {
            Node::Group(_, nested) => members = nested,
            Node::Handle(Handle::Own) => members = THROUGH_REFERENCE,
            Node::Leaf(_) => return None,
        }
    }
    match &members.iter().find(|(name, _)| name == last)?.1 {
        Node::Group(name, nested) if *name == names::VEC3 || *name == names::RGBA => Some(nested),
        _ => None,
    }
}

/// Finds the handle a path names, when it names one rather than a number.
pub(crate) fn handle(parts: &[&str]) -> Option<Handle> {
    let [name] = parts else {
        return None;
    };
    THIS.iter().find_map(|(known, node)| match node {
        Node::Handle(handle) if known == name => Some(*handle),
        _ => None,
    })
}

fn leaf_in(root: &'static [(&'static str, Node)], parts: &[&str]) -> Option<Leaf> {
    let mut members = root;
    let mut steps = parts.iter();
    loop {
        let step = steps.next()?;
        let node = &members.iter().find(|(name, _)| name == step)?.1;
        match node {
            Node::Leaf(leaf) => {
                // A leaf with path left over is not this leaf: `position.x.y`
                // names nothing, and answering it would be worse than refusing.
                return steps.next().is_none().then_some(*leaf);
            }
            Node::Group(_, nested) => members = nested,
            Node::Handle(handle) => {
                // A handle with path left over pivots to what it names, so
                // `this.entity.transform.position.x` resolves — the analyzer
                // accepts it, so the host has to answer it.
                //
                // `Own` names the same entity this call is already about, so
                // the members change and the entity does not. A handle naming
                // something else would need the host to switch entity too, and
                // this match is where whoever adds one will be made to notice.
                match handle {
                    Handle::Own => members = THROUGH_REFERENCE,
                }
            }
        }
    }
}

impl Leaf {
    pub(crate) const fn is_read_only(self) -> bool {
        matches!(self, Self::TransformAxis(vector, _) if vector.is_read_only())
    }

    /// Reads the number this leaf names, or `None` when the entity has no such
    /// component or the payload does not hold one there.
    /// Reads one number, asking for the world transform only if it is the
    /// one being read: it walks every parent, and most reads are local.
    pub(crate) fn read(
        self,
        transform: Option<&Transform3D>,
        world: impl FnOnce() -> Option<Transform3D>,
        components: Option<&std::collections::BTreeMap<String, Json>>,
    ) -> Option<f64> {
        Some(match self {
            Self::TransformAxis(vector, index) if vector.is_world() => {
                f64::from(vector.get(&world()?)[index])
            }
            Self::TransformAxis(vector, index) => f64::from(vector.get(transform?)[index]),
            Self::TransformScalar(scalar) => f64::from(scalar.get(transform?)),
            Self::TransformRotation(index) => f64::from(transform?.rotation[index]),
            Self::Light(_) | Self::Environment(_) => return None,
            Self::Component { component, pointer } => {
                follow(components?.get(component)?, pointer)?.as_f64()?
            }
        })
    }
}

/// Walks a JSON payload by pointer.
pub(crate) fn follow<'a>(value: &'a Json, pointer: &[Seg]) -> Option<&'a Json> {
    pointer.iter().try_fold(value, |value, step| match step {
        Seg::Field(name) => value.get(name),
        Seg::Index(index) => value.get(index),
    })
}

/// Walks a JSON payload by pointer, for writing.
pub(crate) fn follow_mut<'a>(value: &'a mut Json, pointer: &[Seg]) -> Option<&'a mut Json> {
    pointer.iter().try_fold(value, |value, step| match step {
        Seg::Field(name) => value.get_mut(name),
        Seg::Index(index) => value.get_mut(index),
    })
}
