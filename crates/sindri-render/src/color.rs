use thiserror::Error;

/// The color format every Sindri color target uses.
///
/// Color handling is a round trip that only closes if both halves agree.
/// Source pixels are authored in sRGB, so [`crate::Texture2D`] uploads them in
/// this format and sampling decodes them to linear. Shaders then work in
/// linear, so a color target must re-encode on write — which only an sRGB
/// format does.
///
/// A target that skips the encode stores linear values as though they were
/// sRGB, which crushes everything dark and saturated: an orange of
/// `(240, 114, 43)` lands as `(224, 44, 5)` and a navy of `(18, 34, 55)` as
/// `(1, 3, 9)`. The image still renders, so nothing fails — it is simply the
/// wrong color. Every offscreen and in-editor target shares this constant so
/// the two halves cannot drift apart.
///
/// Swapchains are the exception: their format is negotiated with the surface,
/// so [`crate::require_srgb_target`] checks the negotiated one instead.
pub const COLOR_TARGET_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;

/// The format of a world drawn in high dynamic range: linear, and with room
/// above white, so a lamp stays brighter than the wall beside it until the
/// frame's tone curve decides how both are shown.
pub const HDR_WORLD_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

/// What a pipeline draws into: a color format, and how many samples of it a
/// pixel holds.
///
/// More than one is multisampling: an edge, a bevel or a wire thinner than a
/// pixel covers some of its samples and is averaged into it, where one sample
/// either catches it or misses it and leaves a row of dots.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct WorldTarget {
    pub format: wgpu::TextureFormat,
    pub samples: u32,
}

impl WorldTarget {
    /// The one count every device draws an [`HDR_WORLD_FORMAT`] target with.
    pub const SMOOTH: u32 = 4;

    /// A world in high dynamic range, its edges smoothed or not.
    #[must_use]
    pub const fn hdr(smooth: bool) -> Self {
        Self {
            format: HDR_WORLD_FORMAT,
            samples: if smooth { Self::SMOOTH } else { 1 },
        }
    }

    pub(crate) fn multisample(self) -> wgpu::MultisampleState {
        wgpu::MultisampleState {
            count: self.samples,
            ..wgpu::MultisampleState::default()
        }
    }
}

/// An ordinary target: one sample a pixel.
impl From<wgpu::TextureFormat> for WorldTarget {
    fn from(format: wgpu::TextureFormat) -> Self {
        Self { format, samples: 1 }
    }
}

/// WGSL that lets one shader draw onto either view of a color target.
///
/// A screen's interface is composited as a browser composites a page: in
/// sRGB, so a translucent panel, a soft shadow and a glyph's antialiased edge
/// mix with what is behind them the way they do in the design they were
/// copied from. A host that wants that hands the frame a second view of its
/// target in the format without the sRGB suffix ([`overlay_view_format`]),
/// and the overlay's pipelines draw onto it with `SINDRI_ENCODED` set: the
/// shader encodes its linear result itself, and the hardware blends the
/// encoded values. The world is still lit and blended in linear.
pub(crate) const ENCODE_WGSL: &str = "
override SINDRI_ENCODED: bool = false;

/// The shader's linear result, encoded to sRGB when this pipeline draws onto
/// an encoded view; as it is otherwise.
fn sindri_encode(rgb: vec3<f32>) -> vec3<f32> {
    if !SINDRI_ENCODED {
        return rgb;
    }
    let c = max(rgb, vec3<f32>(0.0));
    let low = c * 12.92;
    let high = 1.055 * pow(c, vec3<f32>(1.0 / 2.4)) - vec3<f32>(0.055);
    return select(high, low, c <= vec3<f32>(0.0031308));
}
";

/// The pipeline constants that make a pipeline draw onto the encoded view.
pub(crate) fn encode_constants(encoded: bool) -> &'static [(&'static str, f64)] {
    if encoded {
        &[("SINDRI_ENCODED", 1.0)]
    } else {
        &[]
    }
}

/// The format of the view the interface is composited onto: the target's
/// own, without the sRGB encode, so blending happens on encoded values as a
/// browser's does. A host creates its target with this in its view formats.
#[must_use]
pub fn overlay_view_format(target: wgpu::TextureFormat) -> wgpu::TextureFormat {
    target.remove_srgb_suffix()
}

/// Rejects a color target that would skip the sRGB encode.
///
/// Hosts that negotiate their format with a surface call this rather than
/// assuming they were given an sRGB one.
pub fn require_srgb_target(format: wgpu::TextureFormat) -> Result<(), ColorSpaceError> {
    if format.is_srgb() {
        Ok(())
    } else {
        Err(ColorSpaceError::NonSrgbTarget(format))
    }
}

#[derive(Clone, Copy, Debug, Error, PartialEq, Eq)]
pub enum ColorSpaceError {
    #[error(
        "color target format {0:?} is not sRGB, so linear shader output would be stored without \
         being encoded and every color would render too dark"
    )]
    NonSrgbTarget(wgpu::TextureFormat),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shared_target_format_encodes_srgb() {
        assert!(
            COLOR_TARGET_FORMAT.is_srgb(),
            "a linear color target silently darkens every rendered color"
        );
    }

    #[test]
    fn non_srgb_targets_are_rejected_by_name() {
        assert_eq!(require_srgb_target(COLOR_TARGET_FORMAT), Ok(()));
        assert_eq!(
            require_srgb_target(wgpu::TextureFormat::Rgba8Unorm),
            Err(ColorSpaceError::NonSrgbTarget(
                wgpu::TextureFormat::Rgba8Unorm
            ))
        );
        assert_eq!(
            require_srgb_target(wgpu::TextureFormat::Bgra8Unorm),
            Err(ColorSpaceError::NonSrgbTarget(
                wgpu::TextureFormat::Bgra8Unorm
            ))
        );
    }
}
