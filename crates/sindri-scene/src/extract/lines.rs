//! Lines a script draws to show what it thinks it is doing.
//!
//! Drawn over everything, as wide on the screen however far away they are:
//! a line hidden by the wall it is about would answer nothing.

use glam::{Mat4, Vec2, Vec3, Vec4};
use sindri_render::{
    ExtractedFrame, FrameCamera, FrameCommand, FramePass, RenderLayer, RenderStage, Shape,
    ShapeBlend, ShapeInstance, Viewport,
};

use super::camera::ResolvedCameras;

/// How many pixels of a view's height go to one pixel of a line's width, so
/// one is as easy to see on a dense screen.
const HEIGHT_PER_PIXEL: f32 = 240.0;

/// A straight line in the world, for whoever is making the game to see.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WorldLine {
    pub from: [f32; 3],
    pub to: [f32; 3],
    pub color: [f32; 4],
}

/// Pushes `lines` as one batch over the finished frame, interface included.
pub(super) fn push_lines(
    lines: &[WorldLine],
    cameras: &ResolvedCameras,
    frame: &mut ExtractedFrame,
) {
    let Some(camera) = cameras.world else {
        return;
    };
    let viewport = frame.viewport();
    let size = pixels(viewport);
    let instances: Vec<ShapeInstance> = lines
        .iter()
        .filter_map(|line| on_screen(line, camera.view_projection, size))
        .collect();
    if instances.is_empty() {
        return;
    }
    frame.push(FramePass::new(
        RenderStage::Overlay,
        RenderLayer(i32::MAX),
        FrameCamera {
            view_projection: Mat4::from_scale(Vec3::new(2.0 / size.x, 2.0 / size.y, 1.0)),
            position: Vec3::ZERO,
        },
        FrameCommand::Shapes {
            blend: ShapeBlend::Over,
            instances,
        },
    ));
}

#[allow(clippy::cast_precision_loss)]
fn pixels(viewport: Viewport) -> Vec2 {
    Vec2::new(viewport.width as f32, viewport.height as f32)
}

/// A line as a thin rectangle in pixels from the middle of the view, or `None`
/// where all of it is behind the camera or it goes nowhere on the screen.
fn on_screen(line: &WorldLine, view_projection: Mat4, size: Vec2) -> Option<ShapeInstance> {
    let mut from = view_projection * Vec3::from_array(line.from).extend(1.0);
    let mut to = view_projection * Vec3::from_array(line.to).extend(1.0);
    // What is nearer than the near plane has no place on the screen, and a
    // line that crosses it is cut there rather than flipped through it.
    match (from.z >= 0.0, to.z >= 0.0) {
        (true, true) => {}
        (false, false) => return None,
        (true, false) => to = cut(to, from),
        (false, true) => from = cut(from, to),
    }
    let place = |point: Vec4| {
        let place = point.truncate().truncate() / point.w * size * 0.5;
        (point.w > 0.0 && place.is_finite()).then_some(place)
    };
    let (from, to) = (place(from)?, place(to)?);
    let along = to - from;
    let across = along.try_normalize()?.perp() * (size.y / HEIGHT_PER_PIXEL).max(2.0);
    let model = Mat4::from_cols(
        along.extend(0.0).extend(0.0),
        across.extend(0.0).extend(0.0),
        Vec4::Z,
        ((from + to) * 0.5).extend(0.5).extend(1.0),
    );
    Some(ShapeInstance::filled(model, Shape::Rect, line.color))
}

/// Where the line from `behind` to `ahead` meets the near plane.
fn cut(behind: Vec4, ahead: Vec4) -> Vec4 {
    behind.lerp(ahead, behind.z / (behind.z - ahead.z))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: Vec2 = Vec2::new(200.0, 100.0);

    fn seen(from: Vec3, to: Vec3) -> Option<Mat4> {
        let camera = sindri_render::perspective_projection(1.0, 2.0, 0.1, 100.0);
        let line = WorldLine {
            from: from.to_array(),
            to: to.to_array(),
            color: [1.0; 4],
        };
        on_screen(&line, camera, SIZE).map(ShapeInstance::model)
    }

    #[test]
    fn a_line_is_as_wide_near_as_far() {
        for depth in [-1.0, -50.0] {
            let model = seen(Vec3::new(-0.1, 0.0, depth), Vec3::new(0.1, 0.0, depth)).unwrap();
            assert!((model.y_axis.length() - 2.0).abs() < 1.0e-4);
        }
    }

    #[test]
    fn a_line_that_passes_the_camera_is_cut_where_it_does() {
        let ahead = Vec3::new(0.0, -1.0, -5.0);
        let whole = seen(ahead, Vec3::new(0.0, -1.0, 5.0)).unwrap();
        // It runs from where `ahead` is seen down past the bottom of the view,
        // not up through the top as the half behind the camera would.
        let bottom = whole.w_axis.y - whole.x_axis.y.abs() / 2.0;
        let top = whole.w_axis.y + whole.x_axis.y.abs() / 2.0;
        assert!(bottom < -50.0 && top < 0.0, "{bottom} to {top}");
    }

    #[test]
    fn a_line_behind_the_camera_or_to_nowhere_is_not_drawn() {
        assert!(seen(Vec3::Z, Vec3::new(1.0, 0.0, 2.0)).is_none());
        assert!(seen(Vec3::NEG_Z, Vec3::NEG_Z).is_none());
    }
}
