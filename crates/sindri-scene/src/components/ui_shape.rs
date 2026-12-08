//! `sindri.ui.shape`: a drawn shape on the overlay, evaluated rather than
//! painted.
//!
//! The authoring end of [`sindri_render::Shape`]. A sprite covers what an artist
//! drew; this covers what the scene already knows — a panel's border, a cooldown
//! ring, a dashed marker, the grid behind a menu — none of which should be a
//! texture, because each is a number and a texture would have to be re-exported
//! every time the number changed.
//!
//! Overlay only, like [`super::UiImageComponent`], and for the same reason: it
//! is anchored to a corner of the viewport rather than placed in the world. A
//! world-space shape is a separate component and is not here yet.
//!
//! As with the text options, the stored spellings live in `sindri-scene` rather
//! than in `sindri-render`, which takes no serde.

use serde::Deserialize;
use sindri_render::{Shape, ShapeBlend, ShapeInstance};

use crate::UiAnchor;

use super::transparent;

/// What the shape is, before its modifiers.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum UiShapeKind {
    /// A rectangle filling the element, optionally with rounded corners. The
    /// default because it is the panel and the button, which is most of a UI.
    #[default]
    Rect,
    /// An ellipse inscribed in the element — a circle in a square one.
    Ellipse,
    /// A regular polygon with a vertex at the top.
    Polygon,
    /// A lattice of lines. Takes a stroke and ignores a fill, having no inside.
    Grid,
}

impl UiShapeKind {
    /// Every kind, in the order a chooser should offer them.
    pub const ALL: [Self; 4] = [Self::Rect, Self::Ellipse, Self::Polygon, Self::Grid];

    /// The name this kind is stored under.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Rect => "rect",
            Self::Ellipse => "ellipse",
            Self::Polygon => "polygon",
            Self::Grid => "grid",
        }
    }
}

/// How a shape meets what is already behind it.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum UiShapeBlend {
    /// Drawn over what is behind it. Paint.
    #[default]
    Over,
    /// Added to it. Light — which is what a glow, a muzzle flash and a
    /// shockwave are, and what makes two of them overlapping brighter than
    /// either.
    Add,
}

impl UiShapeBlend {
    /// Every mode, in the order a chooser should offer them.
    pub const ALL: [Self; 2] = [Self::Over, Self::Add];

    /// The name this mode is stored under.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Over => "over",
            Self::Add => "add",
        }
    }

    /// Which renderer blend this is.
    #[must_use]
    pub(crate) const fn to_render(self) -> ShapeBlend {
        match self {
            Self::Over => ShapeBlend::Over,
            Self::Add => ShapeBlend::Add,
        }
    }
}

/// What a shape is and how it is drawn, without saying where.
///
/// Shared by the overlay and world components, which differ only in what places
/// them: an anchor on a corner of the viewport, or a transform in the world.
/// Written once because there are eleven fields here and two copies of them
/// would drift within a release.
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct ShapeGeometry {
    #[serde(default)]
    pub kind: UiShapeKind,
    /// How many sides a polygon has, or how many cells a grid is across.
    ///
    /// One number for both because a shape has only one, and a `sides` a grid
    /// ignored beside a `cells` a polygon ignored is two fields that are each
    /// wrong most of the time.
    #[serde(default = "default_count")]
    pub count: f32,
    /// The color inside. Transparent by default, because most of what this
    /// draws is an outline and a filled panel is the exception.
    #[serde(default = "transparent")]
    pub fill: [f32; 4],
    #[serde(default = "transparent")]
    pub stroke: [f32; 4],
    /// How wide the outline is, as a fraction of the element's own size.
    ///
    /// A fraction rather than overlay units, so a shape scaled up is the same
    /// drawing larger rather than the same drawing with thinner lines.
    #[serde(default)]
    pub stroke_width: f32,
    /// How much a rectangle's corners are rounded, as a fraction of its size.
    #[serde(default)]
    pub corner_radius: f32,
    /// How many evenly spaced dashes the outline is broken into. Zero is solid.
    #[serde(default)]
    pub dashes: f32,
    /// How much of its share of the way round each dash covers.
    #[serde(default = "half")]
    pub dash_duty: f32,
    /// Where the outline starts, as a fraction of the way round from the top.
    #[serde(default)]
    pub sweep_start: f32,
    /// How much of the way round the outline is drawn. A full turn is one.
    ///
    /// This is a cooldown, a charge meter and a progress ring: a script writes
    /// the fraction and the shape draws that much of itself.
    #[serde(default = "full")]
    pub sweep_turns: f32,
    #[serde(default)]
    pub blend: UiShapeBlend,
}

/// A shape drawn on the overlay, anchored to a corner of the viewport.
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct UiShapeComponent {
    #[serde(flatten)]
    pub geometry: ShapeGeometry,
    #[serde(default)]
    pub anchor: UiAnchor,
    /// The explicit override on draw order within the overlay.
    #[serde(default)]
    pub layer: i32,
    /// A soft copy of the shape drawn behind it: CSS's `box-shadow`.
    #[serde(default)]
    pub shadow: UiShapeShadow,
    /// CSS's border widths, top, right, bottom, left, in overlay units:
    /// drawn inside the edge, as a CSS border is, and as wide however large
    /// a layout makes the shape. All zero leaves `stroke_width`, a fraction
    /// centred on the edge, in charge.
    #[serde(default)]
    pub border: [f32; 4],
    /// Each side's border colour, in the same order; empty draws every side
    /// in `stroke`.
    #[serde(default)]
    pub border_colors: Vec<[f32; 4]>,
    /// CSS's `border-radius`, in overlay units, so a layout that grows the
    /// shape does not round it more. Negative leaves `corner_radius` in
    /// charge.
    #[serde(default = "unset")]
    pub border_radius: f32,
    /// A CSS gradient drawn instead of `fill`.
    #[serde(default)]
    pub gradient: UiShapeGradient,
}

/// A CSS gradient a shape is filled with: `linear-gradient()` or
/// `radial-gradient()`, from the middle out to the farthest corner.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct UiShapeGradient {
    #[serde(default)]
    pub kind: UiGradientKind,
    /// A linear gradient's direction, in radians clockwise from pointing up,
    /// as CSS measures it: `180deg`, the default, runs top to bottom.
    #[serde(default)]
    pub angle: f32,
    /// Each stop's sRGB-encoded colour with straight alpha, then its position
    /// along the gradient from zero to one: `[r, g, b, a, position]`.
    #[serde(default)]
    pub stops: Vec<[f32; 5]>,
    /// A radial gradient's centre as a share of the shape's width and height
    /// from its top-left: CSS's `at x y`, the middle by default.
    #[serde(default = "middle")]
    pub at: [f32; 2],
}

const fn middle() -> [f32; 2] {
    [0.5, 0.5]
}

/// Which gradient a shape is filled with.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum UiGradientKind {
    /// None: the shape's flat `fill`.
    #[default]
    None,
    Linear,
    Ellipse,
    Circle,
}

impl UiShapeGradient {
    /// This gradient on `instance`, or the instance as it was when there is
    /// none.
    #[must_use]
    pub fn applied(&self, instance: ShapeInstance) -> ShapeInstance {
        let kind = match self.kind {
            UiGradientKind::None => return instance,
            UiGradientKind::Linear => sindri_render::ShapeGradient::Linear { angle: self.angle },
            UiGradientKind::Ellipse => sindri_render::ShapeGradient::Ellipse { at: self.at },
            UiGradientKind::Circle => sindri_render::ShapeGradient::Circle { at: self.at },
        };
        let stops: Vec<([f32; 4], f32)> = self
            .stops
            .iter()
            .map(|stop| ([stop[0], stop[1], stop[2], stop[3]], stop[4]))
            .collect();
        instance.with_gradient(kind, &stops)
    }
}

const fn unset() -> f32 {
    -1.0
}

/// One side of a border drawn on its own: where its middle is from the
/// shape's, how large it is, and its colour.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BorderSide {
    pub offset: [f32; 2],
    pub size: [f32; 2],
    pub color: [f32; 4],
}

impl UiShapeComponent {
    /// Whether a CSS border or radius, in overlay units, sizes this drawing.
    #[must_use]
    pub fn is_css_box(&self) -> bool {
        self.border_radius >= 0.0 || self.border.iter().any(|side| *side > 0.0)
    }

    fn side_width(&self, side: usize) -> f32 {
        let width = self.border[side];
        if width.is_finite() {
            width.max(0.0)
        } else {
            0.0
        }
    }

    fn side_color(&self, side: usize) -> [f32; 4] {
        self.border_colors
            .get(side)
            .copied()
            .unwrap_or(self.geometry.stroke)
    }

    /// Whether every side has the same width and colour, which one stroke
    /// round the shape draws.
    #[must_use]
    pub fn is_uniform_border(&self) -> bool {
        (1..4).all(|side| {
            (self.side_width(side) - self.side_width(0)).abs() <= f32::EPSILON
                && self
                    .side_color(side)
                    .iter()
                    .zip(self.side_color(0))
                    .all(|(a, b)| (a - b).abs() <= f32::EPSILON)
        })
    }

    /// The geometry drawn for a shape laid out at `size`, and the size it is
    /// drawn at.
    ///
    /// Without a CSS border this is the stored geometry at `size`. With a
    /// uniform one, the drawing is inset by half the border on every side,
    /// so its centred stroke covers exactly the band inside the edge that a
    /// CSS border does, and the overlay-unit lengths become the fractions the
    /// renderer measures in. Sides that differ are drawn by
    /// [`Self::border_sides`] instead, and this draws no stroke.
    #[must_use]
    pub fn drawn(&self, size: [f32; 2]) -> (ShapeGeometry, [f32; 2]) {
        let mut geometry = self.geometry.clone();
        let size = [size[0].abs(), size[1].abs()];
        let uniform = self.is_uniform_border();
        let border = if uniform {
            self.side_width(0).min(size[0].min(size[1]) * 0.5)
        } else {
            0.0
        };
        let drawn = [(size[0] - border).max(0.0), (size[1] - border).max(0.0)];
        let shorter = drawn[0].min(drawn[1]);
        if shorter <= f32::EPSILON {
            return (geometry, drawn);
        }
        if !uniform {
            geometry.stroke_width = 0.0;
        } else if border > 0.0 {
            geometry.stroke_width = border / shorter;
            geometry.stroke = self.side_color(0);
        }
        if self.border_radius >= 0.0 {
            // A CSS radius is of the outer edge; the drawing's edge runs
            // through the middle of the border, half a border further in.
            // Clamped to a pill, as CSS clamps a radius larger than the box.
            let radius = (self.border_radius - border * 0.5)
                .max(0.0)
                .min(shorter * 0.5);
            geometry.corner_radius = radius / shorter;
        }
        (geometry, drawn)
    }

    /// A border whose sides differ, as one strip per drawn side inside the
    /// edge, top and bottom running the full width as CSS's do. Empty when
    /// one stroke draws it.
    #[must_use]
    pub fn border_sides(&self, size: [f32; 2]) -> Vec<BorderSide> {
        if self.is_uniform_border() {
            return Vec::new();
        }
        let [width, height] = [size[0].abs(), size[1].abs()];
        let [top, right, bottom, left] = [0, 1, 2, 3].map(|side| self.side_width(side));
        let middle = (height - top - bottom).max(0.0);
        let strips = [
            ([0.0, (height - top) * 0.5], [width, top]),
            (
                [(width - right) * 0.5, (bottom - top) * 0.5],
                [right, middle],
            ),
            ([0.0, (bottom - height) * 0.5], [width, bottom]),
            ([(left - width) * 0.5, (bottom - top) * 0.5], [left, middle]),
        ];
        strips
            .into_iter()
            .enumerate()
            .filter(|(_, (_, size))| size[0] > 0.0 && size[1] > 0.0)
            .map(|(side, (offset, size))| BorderSide {
                offset,
                size,
                color: self.side_color(side),
            })
            .filter(|side| side.color[3] > 0.0)
            .collect()
    }

    /// The corner radius of the outer edge at `size`, in overlay units.
    #[must_use]
    pub fn outer_radius(&self, size: [f32; 2]) -> f32 {
        let shorter = size[0].abs().min(size[1].abs());
        if self.border_radius >= 0.0 {
            self.border_radius.min(shorter * 0.5)
        } else {
            self.geometry.corner_radius.max(0.0) * shorter
        }
    }
}

/// A shadow cast by an overlay shape, in overlay units.
///
/// The shape's own silhouette, grown by `spread`, moved by `offset` and
/// blurred over `blur`, in `color`. Transparent by default, which draws none.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
pub struct UiShapeShadow {
    #[serde(default = "transparent")]
    pub color: [f32; 4],
    /// How far the shadow is moved. Up is positive, so a shadow falling below
    /// the shape reads negative.
    #[serde(default)]
    pub offset: [f32; 2],
    /// How wide the soft edge is.
    #[serde(default)]
    pub blur: f32,
    /// How much larger than the shape the shadow is, on every side.
    #[serde(default)]
    pub spread: f32,
}

impl Default for UiShapeShadow {
    fn default() -> Self {
        Self {
            color: transparent(),
            offset: [0.0, 0.0],
            blur: 0.0,
            spread: 0.0,
        }
    }
}

impl UiShapeShadow {
    /// Whether there is anything to draw.
    #[must_use]
    pub fn is_drawn(self) -> bool {
        self.color[3] > 0.0
    }

    /// The shadow of `geometry` for a shape of `size`: its silhouette alone,
    /// filled and feathered. `None` when there is none to draw.
    ///
    /// Returned with the size the shadow is drawn at, which the caller turns
    /// into a model; the feather is a fraction of that size's shorter side,
    /// which is what the renderer measures it in.
    #[must_use]
    pub fn instance_size(self, size: [f32; 2]) -> Option<[f32; 2]> {
        if !self.is_drawn() {
            return None;
        }
        let spread = if self.spread.is_finite() {
            self.spread
        } else {
            0.0
        };
        let grown = [
            (size[0].abs() + 2.0 * spread).max(0.0),
            (size[1].abs() + 2.0 * spread).max(0.0),
        ];
        (grown[0] > 0.0 && grown[1] > 0.0).then_some(grown)
    }
}

/// A shape drawn in the world, placed by its entity's transform.
///
/// The same drawing as [`UiShapeComponent`] through a different camera, which
/// is the whole difference: this one is somewhere in the scene, is hidden by
/// what is in front of it, and moves when the view does. It is what an enemy, a
/// shockwave, an orbit ring and a pickup are, none of which should be a
/// texture — each is a shape the game already knows the numbers for.
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct ShapeComponent {
    #[serde(flatten)]
    pub geometry: ShapeGeometry,
    /// The explicit override on draw order, which beats distance.
    #[serde(default)]
    pub layer: i32,
}

const fn default_count() -> f32 {
    6.0
}

const fn half() -> f32 {
    0.5
}

const fn full() -> f32 {
    1.0
}

impl ShapeGeometry {
    /// The drawable this stored shape is.
    ///
    /// The single place a stored shape becomes a drawn one, so the frame, the
    /// editor's pick box and anything else that has to agree about what is on
    /// screen all read the same answer.
    #[must_use]
    pub fn instance(&self, model: glam::Mat4) -> ShapeInstance {
        let kind = match self.kind {
            UiShapeKind::Rect => Shape::Rect,
            UiShapeKind::Ellipse => Shape::Ellipse,
            UiShapeKind::Polygon => Shape::Polygon { sides: self.count },
            UiShapeKind::Grid => Shape::Grid { cells: self.count },
        };
        ShapeInstance::filled(model, kind, self.fill)
            .with_stroke(self.stroke_width.max(0.0), self.stroke)
            .with_corner_radius(self.corner_radius)
            .dashed(self.dashes.max(0.0), self.dash_duty)
            .swept(self.sweep_start, self.sweep_turns)
    }

    /// Which renderer blend this shape's batch uses.
    #[must_use]
    pub(crate) const fn blend(&self) -> ShapeBlend {
        self.blend.to_render()
    }
}

impl sindri_core::SceneComponent for UiShapeComponent {
    const TYPE_NAME: &'static str = "sindri.ui.shape";
}

impl sindri_core::SceneComponent for ShapeComponent {
    const TYPE_NAME: &'static str = "sindri.shape";
}

#[cfg(test)]
// The sizes compared exactly here are written as given, not computed.
#[allow(clippy::float_cmp)]
mod tests {
    use super::UiShapeComponent;

    fn shape(payload: serde_json::Value) -> UiShapeComponent {
        serde_json::from_value(payload).expect("a shape")
    }

    #[test]
    fn a_css_border_keeps_its_width_however_large_the_shape_is_laid_out() {
        let shape = shape(
            serde_json::json!({ "border": [0.005, 0.005, 0.005, 0.005], "border_radius": 0.02 }),
        );
        for size in [[0.2_f32, 0.1], [1.6, 0.9]] {
            let (geometry, drawn) = shape.drawn(size);
            let shorter = drawn[0].min(drawn[1]);
            // Inset by half the border, so the centred stroke covers the band
            // inside the edge, the same width in overlay units at any size.
            assert!((drawn[0] - (size[0] - 0.005)).abs() < 1e-6);
            assert!((geometry.stroke_width * shorter - 0.005).abs() < 1e-6);
            assert!((geometry.corner_radius * shorter - 0.0175).abs() < 1e-6);
        }
    }

    #[test]
    fn a_radius_larger_than_the_box_makes_a_pill() {
        let shape = shape(serde_json::json!({ "border_radius": 9.0 }));
        let (geometry, _) = shape.drawn([0.4, 0.1]);
        assert!((geometry.corner_radius - 0.5).abs() < 1e-6);
        assert!((shape.outer_radius([0.4, 0.1]) - 0.05).abs() < 1e-6);
    }

    #[test]
    fn without_a_css_border_the_fractions_are_drawn_as_stored() {
        let shape = shape(serde_json::json!({ "stroke_width": 0.1, "corner_radius": 0.2 }));
        assert!(!shape.is_css_box());
        let (geometry, drawn) = shape.drawn([0.4, 0.2]);
        assert_eq!(drawn, [0.4, 0.2]);
        assert!((geometry.stroke_width - 0.1).abs() < f32::EPSILON);
        assert!((geometry.corner_radius - 0.2).abs() < f32::EPSILON);
    }

    #[test]
    fn a_border_on_one_side_is_drawn_as_that_side_alone() {
        let shape = shape(serde_json::json!({
            "border": [0.0, 0.0, 0.01, 0.0],
            "border_colors": [[1.0, 0.0, 0.0, 1.0], [1.0, 0.0, 0.0, 1.0], [1.0, 0.0, 0.0, 1.0], [1.0, 0.0, 0.0, 1.0]]
        }));
        let (geometry, drawn) = shape.drawn([1.0, 0.5]);
        assert_eq!(drawn, [1.0, 0.5]);
        assert!(geometry.stroke_width.abs() < f32::EPSILON);
        let sides = shape.border_sides([1.0, 0.5]);
        assert_eq!(sides.len(), 1);
        assert_eq!(sides[0].size, [1.0, 0.01]);
        assert!((sides[0].offset[1] + 0.245).abs() < 1e-6);
    }
}
