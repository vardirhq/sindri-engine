//! Where a line of text goes: how tall a line is, and where its baseline
//! sits in it, read from the face's own metrics as a browser reads them.

use glyphon::cosmic_text::Font;

use super::{LaidOut, TextRenderer};
use crate::text::TextInstance;

/// `line-height: normal` for a font whose metrics could not be read: the
/// share browsers fall back to.
const NORMAL_FALLBACK: f32 = 1.2;

/// A face's `line-height: normal` as a share of its size, read as a browser
/// reads it: the horizontal header's ascent, descent and line gap, or the
/// OS/2 table's typographic ones where the font asks for those.
pub(super) fn normal_line(font: &Font) -> Option<f32> {
    let [ascent, descent, gap] = face_metrics(font)?;
    let line = ascent + descent + gap;
    (line.is_finite() && line > 0.0).then_some(line)
}

/// A face's ascent, descent and line gap as shares of its size.
pub(super) fn face_metrics(font: &Font) -> Option<[f32; 3]> {
    let metrics = font.as_swash().metrics(&[]);
    let em = f32::from(metrics.units_per_em);
    (em > 0.0).then(|| {
        [
            metrics.ascent / em,
            metrics.descent / em,
            metrics.leading / em,
        ]
    })
}

impl TextRenderer {
    /// The distance between baselines for `instance` at `size`: its own
    /// line height, kept as the same share of its size when the size is
    /// fitted, or for `line-height: normal` (a line height of zero) the
    /// font's own, as CSS's initial value is.
    pub(super) fn leading(&self, instance: &TextInstance, size: f32) -> f32 {
        if instance.line_height > 0.0 {
            return instance.line_height / instance.font_size * size;
        }
        // On a screen whose pixels are known, the face's metrics are each
        // rounded to whole pixels first, as Blink rounds them, so a line is
        // as tall as a browser makes it.
        if let (Some((pixel, _)), Some([ascent, descent, gap])) =
            (instance.pixel_rows, self.face_metrics.get(instance.font()))
            && pixel > 0.0
        {
            let pixels = size / pixel;
            let line =
                (ascent * pixels).round() + (descent * pixels).round() + (gap * pixels).round();
            return line * pixel;
        }
        self.normal_lines
            .get(instance.font())
            .copied()
            .unwrap_or(NORMAL_FALLBACK)
            * size
    }

    /// Where a browser puts a line's baseline, in the units the string is
    /// placed in: the face's ascent, descent and line gap each rounded to
    /// whole pixels at the drawn size, as Blink rounds them, and the glyphs
    /// centred in the line box on that rounded height, the odd pixel below.
    pub(super) fn css_baseline(
        &self,
        instance: &TextInstance,
        laid: &LaidOut,
        line_top: f32,
        origin_y: f32,
        pixel: f32,
    ) -> Option<f32> {
        let [ascent, descent, gap] = *self.face_metrics.get(instance.font())?;
        if pixel <= 0.0 {
            return None;
        }
        // The drawn size: one raster em is `laid.scale` units per raster pixel.
        let size = laid.scale * crate::RASTER_EM / pixel;
        let (ascent, descent) = ((ascent * size).round(), (descent * size).round());
        let line = if instance.line_height > 0.0 {
            instance.line_height / instance.font_size * size
        } else {
            ascent + descent + (gap * size).round()
        };
        let above = ((line - (ascent + descent)) / 2.0).floor() + ascent;
        Some(origin_y - line_top * laid.scale - above * pixel)
    }
}
