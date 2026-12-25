//! Compose movement and support without storing gameplay state in physics.

use sindri_core::EntityId;

use super::slide::SlideRequest2d;
use super::slope::SlopeLimit2d;
use super::{PhysicsWorld2d, r2};
use crate::validate::finite2;
use crate::{
    ColliderShape2d, GroundedSlideMotion2d, GroundedSlideOptions2d, PhysicsError, PhysicsPose2d,
    RaycastFilter2d,
};

impl PhysicsWorld2d {
    /// Computes sliding, optional stepping, support and downward snapping.
    ///
    /// Snapping defaults off. Requested upward motion suppresses snapping and
    /// grounded state, even if a ceiling blocks ascent. Steep support never
    /// snaps. Does not mutate a body, store prior grounded state or recover
    /// initial overlap with ordinary solids. A probe just inside a one-way
    /// support face is first moved onto it, unless leaving or dropping; the
    /// returned translation includes that. One-way support-side/cone policy applies to all phases;
    /// drop-through ignores only one-way solids for this request.
    /// Opt-in support snapshots add swept carry first. Steps require starting support
    /// and clear lift/forward/landing sweeps. Steep contacts cannot
    /// create upward motion beyond the remaining request's positive rise;
    /// downhill sliding and explicit jumps remain possible.
    ///
    /// # Errors
    /// Rejects invalid shape, pose, displacement, options or query destination.
    pub fn move_and_slide_grounded(
        &self,
        shape: ColliderShape2d,
        pose: PhysicsPose2d,
        displacement: [f32; 2],
        options: GroundedSlideOptions2d,
        filter: RaycastFilter2d,
    ) -> Result<GroundedSlideMotion2d, PhysicsError> {
        self.move_and_slide_grounded_where(shape, pose, displacement, options, filter, |_| true)
    }

    /// [`Self::move_and_slide_grounded`] with a stable whole-entity predicate.
    ///
    /// The same filter and predicate apply to movement and support probing.
    ///
    /// # Errors
    /// As [`Self::move_and_slide_grounded`].
    pub fn move_and_slide_grounded_where(
        &self,
        shape: ColliderShape2d,
        pose: PhysicsPose2d,
        displacement: [f32; 2],
        options: GroundedSlideOptions2d,
        filter: RaycastFilter2d,
        mut include: impl FnMut(EntityId) -> bool,
    ) -> Result<GroundedSlideMotion2d, PhysicsError> {
        options.validate()?;
        let request = SlideRequest2d {
            one_way: Some(options.drop_through),
            shape,
            pose,
            displacement,
            options: options.slide,
            filter,
        };
        let platform = self.carry_platform(request, options, &mut include)?;
        let carry = platform
            .as_ref()
            .map_or([0.0; 2], |carry| carry.motion.translation);
        let moved = |by: [f32; 2]| PhysicsPose2d {
            position: [pose.position[0] + by[0], pose.position[1] + by[1]],
            rotation: pose.rotation,
        };
        // After the carry: a rising platform has already brought its rider out.
        let settle = self.settle_on_one_way(
            SlideRequest2d {
                pose: moved(carry),
                ..request
            },
            &mut include,
        )?;
        let first = [carry[0] + settle[0], carry[1] + settle[1]];
        let mut result = self.grounded_slide(
            SlideRequest2d {
                pose: moved(first),
                ..request
            },
            options,
            &mut include,
        )?;
        result.translation[0] += first[0];
        result.translation[1] += first[1];
        finite2("platform_total_translation", result.translation)?;
        finite2(
            "platform_total_destination",
            [
                pose.position[0] + result.translation[0],
                pose.position[1] + result.translation[1],
            ],
        )?;
        result.platform = platform;
        Ok(result)
    }

    fn grounded_slide(
        &self,
        request: SlideRequest2d,
        options: GroundedSlideOptions2d,
        mut include: impl FnMut(EntityId) -> bool,
    ) -> Result<GroundedSlideMotion2d, PhysicsError> {
        let SlideRequest2d {
            shape,
            pose,
            displacement,
            filter,
            ..
        } = request;
        let up = r2::Vector::new(options.up[0], options.up[1]).normalize();
        let slide = self.slide_with_policy(
            SlideRequest2d {
                shape,
                pose,
                displacement,
                options: options.slide,
                one_way: request.one_way,
                filter,
            },
            Some(SlopeLimit2d::new(up, options.max_slope_angle)),
            &mut include,
        )?;
        let endpoint = PhysicsPose2d {
            position: [
                pose.position[0] + slide.translation[0],
                pose.position[1] + slide.translation[1],
            ],
            rotation: pose.rotation,
        };
        let ascending = r2::Vector::new(displacement[0], displacement[1]).dot(up) > 0.0;
        let mut ground_options = options.ground_options();
        if ascending || slide.started_penetrating {
            ground_options.max_distance = 0.0;
        }
        let ground = self.probe_ground_with_policy(
            shape,
            endpoint,
            ground_options,
            filter,
            request.one_way,
            &mut include,
        )?;
        let grounded = !ascending && !slide.started_penetrating && ground.walkable;
        let snap = if grounded {
            -up * ground.hit.map_or(0.0, |hit| hit.distance)
        } else {
            r2::Vector::ZERO
        };
        let translation = [slide.translation[0] + snap.x, slide.translation[1] + snap.y];
        finite2("grounded_translation", translation)?;
        finite2(
            "grounded_destination",
            [
                pose.position[0] + translation[0],
                pose.position[1] + translation[1],
            ],
        )?;
        let result = GroundedSlideMotion2d {
            translation,
            slide,
            ground,
            snap_translation: [snap.x, snap.y],
            step_translation: [0.0; 2],
            platform: None,
            grounded,
        };
        Ok(self
            .try_step(
                SlideRequest2d {
                    shape,
                    pose,
                    displacement,
                    options: options.slide,
                    one_way: request.one_way,
                    filter,
                },
                options,
                &result,
                &mut include,
            )?
            .unwrap_or(result))
    }
}
