//! Conservative tests of what a view can hold, shared by whoever decides what
//! a frame draws and by the shadow passes deciding what may cast.

use glam::{DMat4, DVec4, Mat4, Vec3, Vec4};

/// Whether any part of an axis-aligned box could be inside a view.
///
/// A box is rejected only when all eight corners lie beyond the same clip
/// plane. That can retain a box which does not really intersect the frustum,
/// but it cannot cut a visible piece out of the world.
#[must_use]
pub fn aabb_in_view(min: Vec3, max: Vec3, view_projection: Mat4) -> bool {
    let clip = corners(min, max).map(|corner| view_projection * corner.extend(1.0));
    !beyond_one_plane(&clip)
}

/// The world-space box around a local box placed by `model`, or `None` when
/// the placement is not finite and the caller should keep the object.
#[must_use]
pub fn placed_aabb(model: Mat4, min: Vec3, max: Vec3) -> Option<(Vec3, Vec3)> {
    let mut low = Vec3::splat(f32::INFINITY);
    let mut high = Vec3::splat(f32::NEG_INFINITY);
    for corner in corners(min, max) {
        let point = model.transform_point3(corner);
        low = low.min(point);
        high = high.max(point);
    }
    (low.is_finite() && high.is_finite()).then_some((low, high))
}

/// Whether anything `light` reaches could be seen through `camera`, both given
/// as view-projections. A light whose whole reach lies beyond one side of the
/// camera's view lights nothing on screen, so its shadows need no casters.
/// Conservative, as [`aabb_in_view`] is.
#[must_use]
pub fn light_reaches_view(light: Mat4, camera: Mat4) -> bool {
    // Double precision: a spotlight's near plane is a thousandth of its range,
    // and unprojecting its far corners is a difference of near-equal numbers.
    let across = camera.as_dmat4() * light.as_dmat4().inverse();
    if !DMat4::is_finite(&across) {
        return true;
    }
    let clip = corners(Vec3::new(-1.0, -1.0, 0.0), Vec3::ONE)
        .map(|corner| across * DVec4::from((corner.as_dvec3(), 1.0)))
        .map(DVec4::as_vec4);
    !beyond_one_plane(&clip)
}

fn corners(min: Vec3, max: Vec3) -> [Vec3; 8] {
    [
        Vec3::new(min.x, min.y, min.z),
        Vec3::new(max.x, min.y, min.z),
        Vec3::new(min.x, max.y, min.z),
        Vec3::new(max.x, max.y, min.z),
        Vec3::new(min.x, min.y, max.z),
        Vec3::new(max.x, min.y, max.z),
        Vec3::new(min.x, max.y, max.z),
        Vec3::new(max.x, max.y, max.z),
    ]
}

fn beyond_one_plane(clip: &[Vec4; 8]) -> bool {
    clip.iter().all(|point| point.x < -point.w)
        || clip.iter().all(|point| point.x > point.w)
        || clip.iter().all(|point| point.y < -point.w)
        || clip.iter().all(|point| point.y > point.w)
        || clip.iter().all(|point| point.z < 0.0)
        || clip.iter().all(|point| point.z > point.w)
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::camera::rh::{proj::directx::perspective, view::look_at_mat4};

    #[test]
    fn rejects_only_boxes_wholly_beyond_one_clip_plane() {
        let seen = |low: f32, high: f32| {
            aabb_in_view(
                Vec3::new(low, -0.5, 0.25),
                Vec3::new(high, 0.5, 0.75),
                Mat4::IDENTITY,
            )
        };
        assert!(seen(-0.5, 0.5));
        assert!(!seen(2.0, 3.0));
        assert!(seen(0.5, 2.0));
    }

    /// A camera at the origin looking down -z, and spotlights around it.
    #[test]
    fn a_light_reaches_the_view_only_when_its_cone_enters_it() {
        let camera =
            perspective(1.0, 1.6, 0.1, 100.0) * look_at_mat4(Vec3::ZERO, Vec3::NEG_Z, Vec3::Y);
        let spot = |eye: Vec3, towards: Vec3| {
            perspective(0.8, 1.0, 0.008, 8.0) * look_at_mat4(eye, eye + towards, Vec3::Y)
        };
        let ahead = Vec3::new(0.0, 0.0, -10.0);
        assert!(light_reaches_view(spot(ahead, Vec3::X), camera));
        // Behind the camera and pointing away; behind it and shining past it.
        let behind = Vec3::new(0.0, 0.0, 3.0);
        assert!(!light_reaches_view(spot(behind, Vec3::Z), camera));
        assert!(light_reaches_view(spot(behind, Vec3::NEG_Z), camera));
        // Off to the side: pointing away from the view, then into it.
        let side = Vec3::new(12.0, 0.0, -10.0);
        assert!(!light_reaches_view(spot(side, Vec3::X), camera));
        assert!(light_reaches_view(spot(side, Vec3::NEG_X), camera));
    }
}
