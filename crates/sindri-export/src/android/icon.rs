//! A project's square icon as a phone shows one.
//!
//! A launcher cuts an icon to a shape of its own choosing out of a larger
//! picture, of which it promises to show only the middle two thirds. So the
//! project's icon is that middle, and its edge runs on around it.

use image::{RgbaImage, imageops};

use super::chunks::{Element, Value};
use crate::write::ExportError;

/// The whole picture's side, at the finest screens there are.
const SIDE: u32 = 432;
/// The part a launcher shows.
const SHOWN: u32 = SIDE / 3 * 2;

/// The icon with its edge run out to the size a launcher cuts from.
pub(super) fn art(icon: &[u8]) -> Result<Vec<u8>, ExportError> {
    let bad = |error: image::ImageError| ExportError::Project(format!("[desktop] icon: {error}"));
    let icon = image::load_from_memory(icon).map_err(bad)?.to_rgba8();
    // A small icon is pixel art more often than not, and stays sharp.
    let filter = if icon.width() < SHOWN / 2 {
        imageops::FilterType::Nearest
    } else {
        imageops::FilterType::Lanczos3
    };
    let icon = imageops::resize(&icon, SHOWN, SHOWN, filter);
    let margin = (SIDE - SHOWN) / 2;
    let inside = |at: u32| at.saturating_sub(margin).min(SHOWN - 1);
    let whole = RgbaImage::from_fn(SIDE, SIDE, |x, y| *icon.get_pixel(inside(x), inside(y)));
    let mut png = std::io::Cursor::new(Vec::new());
    whole
        .write_to(&mut png, image::ImageFormat::Png)
        .map_err(bad)?;
    Ok(png.into_inner())
}

/// The icon Android asks for: the picture `art`, over white where it is clear.
pub(super) fn adaptive(art: u32) -> Element {
    let drawable = |value| vec![("drawable", Some(0x0101_0199), value)];
    Element::new("adaptive-icon", Vec::new()).holding(vec![
        Element::new("background", drawable(Value::Color(0xffff_ffff))),
        Element::new("foreground", drawable(Value::Reference(art))),
    ])
}
