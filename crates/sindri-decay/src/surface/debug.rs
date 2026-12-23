//! Showing what a script thinks it is doing.

use decay_semantic::{Environment, FunctionType, HostType, Type};

pub(crate) const DEBUG: &str = "Debug";

#[derive(Clone, Copy)]
pub(crate) enum DebugCall {
    Line,
    Line3d,
    Circle,
}

pub(crate) const CALLS: &[(&str, DebugCall)] = &[
    ("line", DebugCall::Line),
    ("line3d", DebugCall::Line3d),
    ("circle", DebugCall::Circle),
];

pub(crate) fn add_surface(environment: &mut Environment) {
    let mut debug = HostType::new();
    for (name, call) in CALLS {
        let params = match call {
            DebugCall::Line => vec![Type::Vec2, Type::Vec2, Type::Color],
            DebugCall::Line3d => vec![Type::Vec3, Type::Vec3, Type::Color],
            DebugCall::Circle => vec![Type::Vec2, Type::Number, Type::Color],
        };
        debug = debug.with_function(
            *name,
            FunctionType {
                params,
                return_type: Type::Unit,
            },
        );
    }
    environment.add_type(DEBUG, debug);
    environment.add_value(DEBUG, Type::Named(DEBUG.to_owned()));
}
