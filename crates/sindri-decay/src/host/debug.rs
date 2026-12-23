//! `Debug`: lines over the game, left on the board for a host to draw.

use decay_ir::Path;
use decay_runtime::{RuntimeError, Value};
use sindri_scene::WorldLine;

use super::WorldHost;
use super::convert::{as_f32, number};
use crate::surface::debug::DebugCall;

/// How many sides a circle is drawn with.
const CIRCLE_SIDES: u8 = 32;

impl WorldHost<'_> {
    pub(super) fn debug_call(
        &mut self,
        call: DebugCall,
        path: &Path,
        args: &[Value],
    ) -> Result<Value, RuntimeError> {
        let wrong = |what: &str| RuntimeError::Host(format!("{} takes {what}", path.dotted()));
        let point = |value: &Value| match value {
            Value::Vec2([x, y]) => Ok([as_f32(*x), as_f32(*y), 0.0]),
            Value::Vec3(at) => Ok(at.map(as_f32)),
            _ => Err(wrong("points in the world")),
        };
        let [first, second, Value::Color(color)] = args else {
            return Err(wrong("two places, or a place and a radius, and a Color"));
        };
        let color = color.map(as_f32);
        let from = point(first)?;
        let mut line = |from, to| self.blackboard.draw_line(WorldLine { from, to, color });
        match call {
            DebugCall::Line | DebugCall::Line3d => line(from, point(second)?),
            DebugCall::Circle => {
                let radius = as_f32(number(path, second)?);
                let edge = |side: u8| {
                    let turn = f32::from(side) / f32::from(CIRCLE_SIDES) * std::f32::consts::TAU;
                    let [x, y, z] = from;
                    [x + turn.cos() * radius, y + turn.sin() * radius, z]
                };
                for side in 0..CIRCLE_SIDES {
                    line(edge(side), edge(side + 1));
                }
            }
        }
        Ok(Value::Unit)
    }
}
