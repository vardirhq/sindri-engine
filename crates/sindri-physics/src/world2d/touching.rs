//! Contact geometry for shapes within or at their skin of each other.

use rapier2d::parry::query::{self, Contact};
use rapier2d::parry::shape::Shape;

use super::r2;

/// The contact between two convex shapes no further apart than `within`.
///
/// The geometry library takes a normal from the two nearest points, which at a
/// skin's distance are too close together to say it well: on a flat face it can
/// be out by a thousandth and more. Followed step after step that is a slow
/// drift into or off a surface. Where a box face is what is touched, the
/// normal here is that face's own.
pub(super) fn touching(
    probe: &dyn Shape,
    at: &r2::Pose,
    piece: &dyn Shape,
    pose: &r2::Pose,
    within: f32,
) -> Option<Contact> {
    let mut contact = query::contact(at, probe, pose, piece, within)
        .ok()
        .flatten()?;
    let normal = face_normal(piece, pose, contact.normal2)
        .into_iter()
        .chain(face_normal(probe, at, contact.normal2))
        .find(|&normal| {
            separation(probe, at, piece, pose, normal)
                .is_some_and(|apart| apart >= contact.dist - slack(at, pose))
        });
    if let Some(normal) = normal {
        contact.normal1 = -normal;
        contact.normal2 = normal;
    }
    Some(contact)
}

/// Whether motion this way can never bring the two convex shapes together.
///
/// It cannot if they lie on either side of a box face and it does not lead
/// across that face. Where two boxes are laid flush, what moves along them comes
/// to the corner of the next from less than a skin above it. The nearest points
/// are then on a slant, which reads as a slope too steep to go up; and followed
/// from there, that is a wall where there is nothing in the way.
pub(super) fn passes_by(
    probe: &dyn Shape,
    at: &r2::Pose,
    piece: &dyn Shape,
    pose: &r2::Pose,
    direction: r2::Vector,
) -> bool {
    [(piece, pose), (probe, at)]
        .into_iter()
        .filter(|(shape, _)| shape.as_cuboid().is_some())
        .flat_map(|(_, of)| {
            [r2::Vector::X, r2::Vector::Y].map(|axis| of.rotation.transform_vector(axis))
        })
        .flat_map(|axis| [axis, -axis])
        .any(|normal| {
            direction.dot(normal) >= -f32::EPSILON
                && separation(probe, at, piece, pose, normal).is_some_and(|apart| apart >= 0.0)
        })
}

/// The box axis nearest `towards`, pointing the same way.
fn face_normal(shape: &dyn Shape, pose: &r2::Pose, towards: r2::Vector) -> Option<r2::Vector> {
    shape.as_cuboid()?;
    let along = pose.rotation.transform_vector(r2::Vector::X);
    let across = pose.rotation.transform_vector(r2::Vector::Y);
    let axis = if along.dot(towards).abs() > across.dot(towards).abs() {
        along
    } else {
        across
    };
    Some(if axis.dot(towards) < 0.0 { -axis } else { axis })
}

/// How far apart the shapes are along `normal`. This is the distance between
/// them along the true normal, and less along every other.
fn separation(
    probe: &dyn Shape,
    at: &r2::Pose,
    piece: &dyn Shape,
    pose: &r2::Pose,
    normal: r2::Vector,
) -> Option<f32> {
    // From the piece's own place, to lose nothing far from the origin.
    let mut near = *at;
    near.translation -= pose.translation;
    let mut here = *pose;
    here.translation = r2::Vector::ZERO;
    let bottom = probe.as_support_map()?.support_point(&near, -normal);
    let top = piece.as_support_map()?.support_point(&here, normal);
    Some((bottom - top).dot(normal))
}

/// What rounding may take off a distance between shapes placed so far out.
fn slack(at: &r2::Pose, pose: &r2::Pose) -> f32 {
    let reach = at.translation.length().max(pose.translation.length());
    1.0e-5 + reach * f32::EPSILON * 4.0
}
