//! Put a mover whose feet are just inside a one-way surface on top of it.

use rapier2d::parry::query;
use sindri_core::EntityId;

use super::movement_policy::MovementProbe2d;
use super::slide::SlideRequest2d;
use super::{PhysicsWorld2d, r2};
use crate::{PhysicsError, SlideOptions2d};

impl PhysicsWorld2d {
    /// How far to move first so a shallow one-way overlap becomes support.
    ///
    /// The policy already holds up a probe within its support slop of the face,
    /// as when a jump peaks a little short of it. Left there, the probe would
    /// catch on ordinary ground flush with that face. The way out is swept, so
    /// a ceiling shortens it, and ordinary overlap still prevents any movement.
    pub(super) fn settle_on_one_way(
        &self,
        request: SlideRequest2d,
        mut include: impl FnMut(EntityId) -> bool,
    ) -> Result<[f32; 2], PhysicsError> {
        if request.one_way != Some(false) {
            return Ok([0.0; 2]);
        }
        let (shape, at, wanted) = request.checked()?;
        let probe = MovementProbe2d {
            shape: shape.as_ref(),
            pose: at,
            filter: request.filter,
            one_way: request.one_way,
        };
        let mut deepest = 0.0;
        let mut out = r2::Vector::ZERO;
        self.each_piece_policy(
            probe.shape.compute_aabb(&at),
            probe.filter,
            &mut include,
            |_, piece, pose, policy| {
                let Ok(Some(contact)) = query::contact(&at, probe.shape, &pose, piece, 0.0) else {
                    return;
                };
                if policy.is_some()
                    && contact.dist < deepest
                    && probe.allows(piece, pose, policy, wanted, contact.normal2)
                {
                    deepest = contact.dist;
                    out = contact.normal2 * (request.options.skin - contact.dist);
                }
            },
        );
        if deepest >= 0.0 {
            return Ok([0.0; 2]);
        }
        let motion = self.slide_with_policy(
            SlideRequest2d {
                displacement: out.to_array(),
                // Straight out or not at all: never along what is in the way.
                options: SlideOptions2d {
                    max_iterations: 1,
                    ..request.options
                },
                ..request
            },
            None,
            include,
        )?;
        Ok(motion.translation)
    }
}
