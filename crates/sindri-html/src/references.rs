//! Character references: `&amp;`, `&#8212;`, `&#x2014;` and the named ones
//! a page's text uses.
//!
//! Not HTML's table of two thousand. These are the ones authored UI text
//! reaches for: markup's own five, spaces and dashes, quotes, arrows, and the
//! symbols a game screen shows. A name not here is left as written, so it
//! shows on screen rather than vanishing.

const NAMED: [(&str, &str); 44] = [
    ("amp", "&"),
    ("lt", "<"),
    ("gt", ">"),
    ("quot", "\""),
    ("apos", "'"),
    ("nbsp", "\u{a0}"),
    ("ensp", "\u{2002}"),
    ("emsp", "\u{2003}"),
    ("thinsp", "\u{2009}"),
    ("ndash", "\u{2013}"),
    ("mdash", "\u{2014}"),
    ("hellip", "\u{2026}"),
    ("middot", "\u{b7}"),
    ("bull", "\u{2022}"),
    ("lsquo", "\u{2018}"),
    ("rsquo", "\u{2019}"),
    ("ldquo", "\u{201c}"),
    ("rdquo", "\u{201d}"),
    ("laquo", "\u{ab}"),
    ("raquo", "\u{bb}"),
    ("larr", "\u{2190}"),
    ("uarr", "\u{2191}"),
    ("rarr", "\u{2192}"),
    ("darr", "\u{2193}"),
    ("times", "\u{d7}"),
    ("divide", "\u{f7}"),
    ("plusmn", "\u{b1}"),
    ("minus", "\u{2212}"),
    ("deg", "\u{b0}"),
    ("frac12", "\u{bd}"),
    ("frac14", "\u{bc}"),
    ("frac34", "\u{be}"),
    ("copy", "\u{a9}"),
    ("reg", "\u{ae}"),
    ("trade", "\u{2122}"),
    ("euro", "\u{20ac}"),
    ("pound", "\u{a3}"),
    ("yen", "\u{a5}"),
    ("cent", "\u{a2}"),
    ("sect", "\u{a7}"),
    ("para", "\u{b6}"),
    ("hearts", "\u{2665}"),
    ("check", "\u{2713}"),
    ("star", "\u{2606}"),
];

/// `text` with its character references replaced by the characters they
/// name.
#[must_use]
pub fn decode(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        if let Some((character, length)) = reference(rest) {
            out.push_str(&character);
            rest = &rest[length..];
        } else {
            out.push('&');
            rest = &rest[1..];
        }
    }
    out.push_str(rest);
    out
}

/// The character a reference at the start of `text` names, and how long the
/// reference is.
fn reference(text: &str) -> Option<(String, usize)> {
    let end = text.find(';').filter(|end| *end <= 32)?;
    let body = &text[1..end];
    if let Some(number) = body.strip_prefix('#') {
        let code = match number.strip_prefix(['x', 'X']) {
            Some(hex) => u32::from_str_radix(hex, 16).ok()?,
            None => number.parse().ok()?,
        };
        let character = char::from_u32(code).unwrap_or('\u{fffd}');
        return Some((character.to_string(), end + 1));
    }
    NAMED
        .iter()
        .find(|(name, _)| *name == body)
        .map(|(_, character)| ((*character).to_owned(), end + 1))
}

#[cfg(test)]
mod tests {
    use super::decode;

    #[test]
    fn references_become_their_characters_and_strays_stay() {
        assert_eq!(decode("a &amp; b"), "a & b");
        assert_eq!(decode("&#8212;&#x2014;&mdash;"), "———");
        assert_eq!(decode("24&nbsp;/ 40"), "24\u{a0}/ 40");
        assert_eq!(decode("R&D &unknown; &"), "R&D &unknown; &");
    }
}
