//! `@font-face`: a font file, and the family, weight and style it is.
//!
//! As in CSS, a `font-family` then names a family, and the face nearest the
//! element's weight and style is the file its text is drawn with. The file
//! is resolved against the stylesheet that declared it, as `@use` is.

use crate::{ParseError, composition, parse_declarations};

/// One `@font-face`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FontFace {
    /// The family name, unquoted, as `font-family` names it.
    pub family: String,
    /// The project-relative asset its `src` names.
    pub src: String,
    /// Its weight, `400` for normal and `700` for bold.
    pub weight: u16,
    pub italic: bool,
}

/// Reads one `@font-face` block written in stylesheet `file`.
pub(crate) fn parse(file: &str, body: &str) -> Result<FontFace, ParseError> {
    let declarations = parse_declarations(body)?;
    let missing = |what: &str| ParseError::MissingBlock(format!("@font-face {what}"));
    let family = declarations
        .get("font-family")
        .map(|family| unquote(family).to_owned())
        .filter(|family| !family.is_empty())
        .ok_or_else(|| missing("font-family"))?;
    let reference = declarations
        .get("src")
        .and_then(|src| url(src))
        .ok_or_else(|| missing("src: url(...)"))?;
    let src = composition::resolve_import(file, reference).map_err(|_| missing("src"))?;
    let weight = declarations
        .get("font-weight")
        .map_or(Some(400), |weight| weight_of(weight))
        .ok_or_else(|| missing("font-weight"))?;
    let italic = declarations
        .get("font-style")
        .is_some_and(|style| matches!(style.trim(), "italic" | "oblique"));
    Ok(FontFace {
        family,
        src,
        weight,
        italic,
    })
}

/// The first `url(...)` in a `src` list.
fn url(src: &str) -> Option<&str> {
    let inside = src.split_once("url(")?.1.split_once(')')?.0;
    Some(unquote(inside))
}

pub(crate) fn unquote(text: &str) -> &str {
    text.trim().trim_matches(|c| c == '"' || c == '\'').trim()
}

/// A CSS font weight as a number.
#[must_use]
pub fn weight_of(text: &str) -> Option<u16> {
    match text.trim() {
        "normal" => Some(400),
        "bold" => Some(700),
        other => other
            .parse()
            .ok()
            .filter(|weight| (1..=1000).contains(weight)),
    }
}

/// The face for a `font-family` list at `weight` and slant: the first
/// family with any face, then its face nearest in weight, upright or
/// italic as asked where it can be. `None` when no family is declared, so
/// the element keeps the font it had.
#[must_use]
pub fn choose<'a>(
    faces: &'a [FontFace],
    families: &str,
    weight: u16,
    italic: bool,
) -> Option<&'a FontFace> {
    families.split(',').map(unquote).find_map(|family| {
        faces
            .iter()
            .filter(|face| face.family.eq_ignore_ascii_case(family))
            .min_by_key(|face| (face.italic != italic, face.weight.abs_diff(weight)))
    })
}

#[cfg(test)]
mod tests {
    use super::choose;
    use crate::parse;

    #[test]
    fn a_family_resolves_to_the_nearest_face_beside_its_stylesheet() {
        let sheet = parse(
            r#"
            @font-face { font-family: "Sans"; src: url(fonts/Sans-Medium.ttf); }
            @font-face { font-family: "Sans"; src: url("fonts/Sans-Bold.ttf"); font-weight: 700; }
            "#,
        )
        .expect("parses");
        assert_eq!(sheet.font_faces.len(), 2);
        let bold = choose(&sheet.font_faces, "\"Missing\", Sans, serif", 700, false);
        assert_eq!(
            bold.map(|face| face.src.as_str()),
            Some("fonts/Sans-Bold.ttf")
        );
        let regular = choose(&sheet.font_faces, "Sans", 400, false);
        assert_eq!(
            regular.map(|face| face.src.as_str()),
            Some("fonts/Sans-Medium.ttf")
        );
        assert!(choose(&sheet.font_faces, "serif", 400, false).is_none());
    }
}
