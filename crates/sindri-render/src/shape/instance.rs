//! One shape as the GPU sees it.

use glam::Mat4;

use super::Shape;

/// The most authored polygon vertices one shape carries to the fragment shader.
///
/// Eight keeps the complete shape instance within WebGPU's conservative vertex
/// attribute limit while covering the silhouettes this renderer is for. More
/// elaborate vector art remains a sprite rather than turning this into an SVG
/// implementation by accident.
pub const MAX_POLYGON_POINTS: usize = 8;

/// The most stops a shape's gradient carries.
pub const MAX_GRADIENT_STOPS: usize = 3;

/// The kind of gradient a shape is filled with, as CSS names them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ShapeGradient {
    /// Along a line at `angle` radians clockwise from pointing up: CSS's
    /// `linear-gradient(<angle>, ...)`.
    Linear { angle: f32 },
    /// From `at` out to the farthest corner, stretched with the shape:
    /// `radial-gradient(ellipse at x y, ...)`, CSS's default. `at` is the
    /// centre as a share of the shape's width and height from its top-left,
    /// `[0.5, 0.5]` for the middle, kept within the shape.
    Ellipse { at: [f32; 2] },
    /// From `at` out to the farthest corner, round:
    /// `radial-gradient(circle at x y, ...)`.
    Circle { at: [f32; 2] },
}

/// A single shape quad: what it is, what fills it, and what strokes it.
///
/// Every distance on it — stroke width, corner radius — is a fraction of the
/// shape's own size, so one instance scaled up is the same drawing larger
/// rather than a thicker-lined version of it.
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct ShapeInstance {
    model: [[f32; 4]; 4],
    fill: [f32; 4],
    stroke: [f32; 4],
    /// kind, sides or grid cells, stroke width, corner radius or authored count.
    geometry: [f32; 4],
    /// dash count, dash duty, sweep start, sweep turns.
    pattern: [f32; 4],
    /// Eight 2D vertices packed into four vec4 attributes.
    points: [[f32; 4]; 4],
    /// x is 1 when the frame's 2D lights reach this shape.
    flags: [f32; 4],
}

impl ShapeInstance {
    const ATTRIBUTES: [wgpu::VertexAttribute; 13] = wgpu::vertex_attr_array![
        2 => Float32x4,
        3 => Float32x4,
        4 => Float32x4,
        5 => Float32x4,
        6 => Float32x4,
        7 => Float32x4,
        8 => Float32x4,
        9 => Float32x4,
        10 => Float32x4,
        11 => Float32x4,
        12 => Float32x4,
        13 => Float32x4,
        14 => Float32x4
    ];

    /// A filled shape with no stroke.
    ///
    /// The starting point rather than the common case: most of what this draws
    /// is an outline, which is [`Self::stroked`] or this with a transparent
    /// fill. Both exist because "a filled disc" and "a ring" are different
    /// enough that spelling out which one is meant reads better than a color
    /// with a zero in it.
    #[must_use]
    pub fn filled(model: Mat4, kind: Shape, fill: [f32; 4]) -> Self {
        Self {
            model: model.to_cols_array_2d(),
            fill,
            stroke: [0.0; 4],
            geometry: [kind.tag(), kind.parameter(), 0.0, 0.0],
            // A full turn of undashed outline: the shape of "no pattern", so a
            // caller that never mentions dashes never pays for them.
            pattern: [0.0, 0.0, 0.0, 1.0],
            points: [[0.0; 4]; 4],
            flags: [0.0; 4],
        }
    }

    /// An outline with nothing inside it.
    #[must_use]
    pub fn stroked(model: Mat4, kind: Shape, width: f32, color: [f32; 4]) -> Self {
        Self::filled(model, kind, [0.0; 4]).with_stroke(width, color)
    }

    /// Replaces a regular polygon's generated vertices with authored ones.
    ///
    /// Points are in the same local shape space as every SDF here: a one-unit
    /// shape spans -0.5 through 0.5. Fewer than three points leave the regular
    /// polygon untouched; more than eight are deliberately truncated at the
    /// renderer boundary rather than overflowing the WebGPU attribute budget.
    #[must_use]
    pub fn with_polygon_points(mut self, points: &[[f32; 2]]) -> Self {
        let count = points.len().min(MAX_POLYGON_POINTS);
        if count < 3 {
            return self;
        }
        for (index, point) in points.iter().take(count).enumerate() {
            let packed = index / 2;
            let offset = (index % 2) * 2;
            self.points[packed][offset] = point[0];
            self.points[packed][offset + 1] = point[1];
        }
        #[allow(clippy::cast_precision_loss)]
        {
            self.geometry[3] = count as f32;
        }
        self
    }

    /// Draws a stroke of `width` — a fraction of the shape's size — on its edge.
    #[must_use]
    pub const fn with_stroke(mut self, width: f32, color: [f32; 4]) -> Self {
        self.geometry[2] = width;
        self.stroke = color;
        self
    }

    /// Rounds a rectangle's corners by a fraction of its size. Ignored by every
    /// other kind, which has no corners to round. For a polygon this slot holds
    /// the authored point count instead.
    #[must_use]
    pub const fn with_corner_radius(mut self, radius: f32) -> Self {
        if self.geometry[0] < 1.5 || self.geometry[0] > 2.5 {
            self.geometry[3] = radius;
        }
        self
    }

    /// Fills the shape with a CSS gradient instead of its flat fill: up to
    /// three stops, each an sRGB-encoded colour with straight alpha and a
    /// position along the gradient from zero to one, interpolated as CSS
    /// interpolates them (premultiplied, in sRGB).
    ///
    /// Carried in the slots only a polygon reads, beside the feather, so a
    /// polygon keeps its flat fill and the instance stays within WebGPU's
    /// vertex attribute budget. Fewer than two stops draws the flat fill.
    #[must_use]
    pub fn with_gradient(mut self, gradient: ShapeGradient, stops: &[([f32; 4], f32)]) -> Self {
        let count = stops.len().min(MAX_GRADIENT_STOPS);
        if count < 2 || self.geometry[0] > 1.5 && self.geometry[0] < 2.5 {
            return self;
        }
        let (kind, angle) = match gradient {
            ShapeGradient::Linear { angle } => (1.0, angle),
            ShapeGradient::Ellipse { at } => (2.0, packed_centre(at)),
            ShapeGradient::Circle { at } => (3.0, packed_centre(at)),
        };
        for (index, (color, position)) in stops.iter().take(count).enumerate() {
            self.points[index + 1] = *color;
            self.points[0][index + 1] = *position;
        }
        #[allow(clippy::cast_precision_loss)]
        {
            self.flags[3] = count as f32;
        }
        self.flags[1] = kind;
        self.flags[2] = angle;
        self
    }

    /// Softens the edge of the fill over `width` either side of the outline,
    /// as a fraction of the shape's shorter side: a blurred shadow.
    ///
    /// Carried in the first authored-point slot, which only a polygon reads,
    /// so a polygon keeps a sharp edge and the instance stays within WebGPU's
    /// vertex attribute budget.
    #[must_use]
    pub const fn feathered(mut self, width: f32) -> Self {
        if self.geometry[0] < 1.5 || self.geometry[0] > 2.5 {
            self.points[0][0] = width;
        }
        self
    }

    /// Breaks the outline into `count` evenly spaced dashes, each covering
    /// `duty` of its share of the way round.
    ///
    /// A count rather than a dash length, because what an author is choosing is
    /// how many ticks are on the dial — and a length would have to be respaced
    /// by hand every time the shape's size changed.
    #[must_use]
    pub const fn dashed(mut self, count: f32, duty: f32) -> Self {
        self.pattern[0] = count;
        self.pattern[1] = duty;
        self
    }

    /// Draws only `turns` of the outline, starting `start` of the way round
    /// from the top and going clockwise. One turn is the whole shape.
    ///
    /// This is a progress arc, a charge meter, and a cooldown ring.
    #[must_use]
    pub const fn swept(mut self, start: f32, turns: f32) -> Self {
        self.pattern[2] = start;
        self.pattern[3] = turns;
        self
    }

    /// Lets the frame's 2D lights reach this shape. Off by default, so a
    /// shape over the world, or one that is itself light, is never darkened.
    #[must_use]
    pub const fn lit(mut self, lit: bool) -> Self {
        self.flags[0] = if lit { 1.0 } else { 0.0 };
        self
    }

    /// Whether 2D lights reach this shape.
    pub fn is_lit(self) -> bool {
        self.flags[0] > 0.5
    }

    /// The per-instance model transform.
    #[must_use]
    pub fn model(self) -> Mat4 {
        Mat4::from_cols_array_2d(&self.model)
    }

    /// The color inside the shape.
    #[must_use]
    pub const fn fill(self) -> [f32; 4] {
        self.fill
    }

    /// The color of its outline, and how wide that outline is.
    #[must_use]
    pub const fn stroke(self) -> ([f32; 4], f32) {
        (self.stroke, self.geometry[2])
    }

    #[must_use]
    pub const fn layout() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<Self>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &Self::ATTRIBUTES,
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub(super) struct ShapeUniform {
    pub(super) view_projection: [[f32; 4]; 4],
}

/// A radial gradient's centre in the one float a linear gradient spends on
/// its angle: each share in thousandths, exact within f32's whole numbers.
fn packed_centre(at: [f32; 2]) -> f32 {
    let thousandths = |share: f32| (share.clamp(0.0, 1.0) * 1000.0).round();
    thousandths(at[0]) * 2048.0 + thousandths(at[1])
}

#[cfg(test)]
mod tests {
    use glam::Mat4;

    use super::{MAX_POLYGON_POINTS, Shape, ShapeInstance};

    const RED: [f32; 4] = [1.0, 0.0, 0.0, 1.0];

    /// These are values written straight into a slot and read straight back,
    /// so the comparison really is exact — but a float is a float, and a
    /// tolerance costs nothing and keeps the lint honest rather than silenced.
    #[track_caller]
    fn same(left: &[f32], right: &[f32]) {
        assert_eq!(left.len(), right.len(), "{left:?} against {right:?}");
        for (a, b) in left.iter().zip(right) {
            assert!((a - b).abs() < 1.0e-6, "{left:?} against {right:?}");
        }
    }

    /// A shape with no modifiers is a full undashed turn of outline.
    ///
    /// The default matters more than it looks: the shader reads the sweep as
    /// "how much of the way round to draw", so a zero there would draw nothing
    /// at all and every plain ring in every scene would be invisible.
    #[test]
    fn a_plain_shape_draws_all_the_way_round() {
        let ring = ShapeInstance::stroked(Mat4::IDENTITY, Shape::Ellipse, 0.05, RED);
        same(&[ring.pattern[0]], &[0.0]);
        same(&[ring.pattern[3]], &[1.0]);
        let (color, width) = ring.stroke();
        same(&color, &RED);
        same(&[width], &[0.05]);
        same(&ring.fill(), &[0.0; 4]);
    }

    /// The modifiers compose, and each lands in its own slot.
    #[test]
    fn modifiers_stack_without_overwriting_each_other() {
        let dial = ShapeInstance::stroked(Mat4::IDENTITY, Shape::Ellipse, 0.04, RED)
            .dashed(12.0, 0.5)
            .swept(0.25, 0.5);
        same(&dial.pattern, &[12.0, 0.5, 0.25, 0.5]);
        let (color, width) = dial.stroke();
        same(&color, &RED);
        same(&[width], &[0.04]);
    }

    /// A filled shape can carry a stroke too, which is what a card is.
    #[test]
    fn a_shape_can_be_filled_and_stroked_at_once() {
        let card = ShapeInstance::filled(Mat4::IDENTITY, Shape::Rect, [0.1, 0.1, 0.1, 1.0])
            .with_corner_radius(0.2)
            .with_stroke(0.03, RED);
        same(&card.fill(), &[0.1, 0.1, 0.1, 1.0]);
        let (color, width) = card.stroke();
        same(&color, &RED);
        same(&[width], &[0.03]);
        same(&[card.geometry[3]], &[0.2]);
    }

    /// The kind and its one number reach the GPU, so a hexagon is not a pentagon.
    #[test]
    fn the_kind_reaches_the_instance() {
        let hex = ShapeInstance::filled(Mat4::IDENTITY, Shape::Polygon { sides: 6.0 }, RED);
        same(
            &[hex.geometry[0], hex.geometry[1]],
            &[Shape::Polygon { sides: 6.0 }.tag(), 6.0],
        );
    }

    #[test]
    fn authored_polygon_points_are_packed_for_the_shader() {
        let points = [
            [0.0, -0.5],
            [0.3, 0.3],
            [0.1, 0.25],
            [0.0, 0.4],
            [-0.1, 0.25],
            [-0.3, 0.3],
        ];
        let hull = ShapeInstance::filled(Mat4::IDENTITY, Shape::Polygon { sides: 6.0 }, RED)
            .with_polygon_points(&points);
        same(&[hull.geometry[3]], &[6.0]);
        same(&hull.points[0], &[0.0, -0.5, 0.3, 0.3]);
        same(&hull.points[1], &[0.1, 0.25, 0.0, 0.4]);
        same(&hull.points[2], &[-0.1, 0.25, -0.3, 0.3]);
    }

    #[test]
    fn authored_polygon_points_are_bounded_by_webgpu_attributes() {
        let points = [[0.0, 0.0]; MAX_POLYGON_POINTS + 2];
        let hull = ShapeInstance::filled(Mat4::IDENTITY, Shape::Polygon { sides: 6.0 }, RED)
            .with_polygon_points(&points);
        #[allow(clippy::cast_precision_loss)]
        let expected = MAX_POLYGON_POINTS as f32;
        same(&[hull.geometry[3]], &[expected]);
    }
}
