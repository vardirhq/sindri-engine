//! Building a mesh from a script, one shape at a time.
//!
//! The shapes are whole ones, a box or a turned profile, because a call costs a
//! script far more than the triangles it asks for: a window frame is one call
//! here and sixty vertices worked out by hand.

use decay_semantic::{Environment, FunctionType, HostType, Type};

use super::names::ENTITY;

pub(crate) const MESH: &str = "Mesh";

#[derive(Clone, Copy)]
pub(crate) enum MeshCall {
    Begin,
    Paint,
    Triangle,
    Quad,
    ShadedQuad,
    Box,
    Lathe,
    Finish,
    Glow,
    Remove,
}

pub(crate) const CALLS: &[(&str, MeshCall)] = &[
    ("begin", MeshCall::Begin),
    ("paint", MeshCall::Paint),
    ("triangle", MeshCall::Triangle),
    ("quad", MeshCall::Quad),
    ("shaded_quad", MeshCall::ShadedQuad),
    ("box", MeshCall::Box),
    ("lathe", MeshCall::Lathe),
    ("finish", MeshCall::Finish),
    ("glow", MeshCall::Glow),
    ("remove", MeshCall::Remove),
];

pub(crate) fn add_surface(environment: &mut Environment) {
    let entity = || Type::Named(ENTITY.to_owned());
    let mut mesh = HostType::new();
    for (name, call) in CALLS {
        let (params, return_type) = match call {
            MeshCall::Begin => (Vec::new(), Type::Unit),
            MeshCall::Paint => (vec![Type::Color, Type::Number], Type::Unit),
            MeshCall::Triangle => (vec![Type::Vec3; 3], Type::Unit),
            MeshCall::Quad => (vec![Type::Vec3; 4], Type::Unit),
            MeshCall::ShadedQuad => {
                let mut params = vec![Type::Vec3; 4];
                params.extend([Type::Number, Type::Number, Type::Number, Type::Number]);
                (params, Type::Unit)
            }
            MeshCall::Box => (vec![Type::Vec3; 5], Type::Unit),
            MeshCall::Lathe => (
                vec![Type::Vec3, Type::array_of(Type::Vec2), Type::Number],
                Type::Unit,
            ),
            MeshCall::Finish => (vec![entity()], Type::Number),
            MeshCall::Glow => (vec![entity(), Type::Color, Type::Number], Type::Bool),
            MeshCall::Remove => (vec![entity()], Type::Bool),
        };
        mesh = mesh.with_function(
            *name,
            FunctionType {
                params,
                return_type,
            },
        );
    }
    environment.add_type(MESH, mesh);
    environment.add_value(MESH, Type::Named(MESH.to_owned()));
}
