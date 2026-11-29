//! Shorthands that stand for several declarations.
//!
//! `padding: 4px 8px` is `padding-top: 4px; padding-right: 8px;
//! padding-bottom: 4px; padding-left: 8px`, and as in CSS it is expanded where
//! it is written: a later `padding-top` in the same rule, or a more specific
//! rule's, overrides one side and leaves the rest. The cascade only ever sees
//! the longhands.
//!
//! A value built from `var()` cannot be split before it is substituted, so it
//! is left as the shorthand for the host to split once it is resolved.

/// The shorthands that expand to four sides, and the longhands they stand for,
/// in CSS order: top, right, bottom, left.
const SIDED: [(&str, [&str; 4]); 5] = [
    (
        "margin",
        ["margin-top", "margin-right", "margin-bottom", "margin-left"],
    ),
    (
        "padding",
        [
            "padding-top",
            "padding-right",
            "padding-bottom",
            "padding-left",
        ],
    ),
    (
        "border-width",
        [
            "border-top-width",
            "border-right-width",
            "border-bottom-width",
            "border-left-width",
        ],
    ),
    (
        "border-color",
        [
            "border-top-color",
            "border-right-color",
            "border-bottom-color",
            "border-left-color",
        ],
    ),
    (
        "border-style",
        [
            "border-top-style",
            "border-right-style",
            "border-bottom-style",
            "border-left-style",
        ],
    ),
];

/// The sides a border shorthand sets: `border` every one, `border-top` one.
const BORDERS: [(&str, &[&str]); 5] = [
    ("border", &["top", "right", "bottom", "left"]),
    ("border-top", &["top"]),
    ("border-right", &["right"]),
    ("border-bottom", &["bottom"]),
    ("border-left", &["left"]),
];

/// The border styles CSS names. Weave draws every one but `none` and
/// `hidden` as a solid line.
pub const BORDER_STYLES: [&str; 10] = [
    "none", "hidden", "solid", "dashed", "dotted", "double", "groove", "ridge", "inset", "outset",
];

/// What a longhand holds while its shorthand waits for `var()`: this, the
/// shorthand's name, a separator, and the shorthand's whole value. Once the
/// cascade has substituted the value, [`settle`] splits it.
const PENDING: &str = "\u{1}pending ";

/// The longhands a shorthand stands for, whatever its value, or `None` if
/// `name` is not a shorthand.
#[must_use]
pub fn longhands(name: &str) -> Option<Vec<&'static str>> {
    let sample = match name {
        "flex" => "1",
        "border" | "border-top" | "border-right" | "border-bottom" | "border-left" => {
            "1px solid black"
        }
        _ => "0",
    };
    let expanded = expand(name, sample)?;
    Some(expanded.into_iter().map(|(longhand, _)| longhand).collect())
}

/// A shorthand built from `var()` as its longhands, each waiting for the
/// substitution: so a later or stronger longhand still wins over its part,
/// as in CSS, rather than the whole shorthand landing after the cascade.
#[must_use]
pub fn pending(name: &str, value: &str) -> Option<Vec<(&'static str, String)>> {
    let names = longhands(name)?;
    Some(
        names
            .into_iter()
            .map(|longhand| (longhand, format!("{PENDING}{name}\u{2}{value}")))
            .collect(),
    )
}

/// A longhand's own value once its shorthand's `var()`s are substituted:
/// its part of the split, or `None` if the substituted value does not split.
#[must_use]
pub fn settle(longhand: &str, value: &str) -> Option<Option<String>> {
    let rest = value.strip_prefix(PENDING)?;
    let (name, whole) = rest.split_once('\u{2}')?;
    Some(expand(name, whole).and_then(|parts| {
        parts
            .into_iter()
            .find(|(part, _)| *part == longhand)
            .map(|(_, value)| value)
    }))
}

/// A waiting longhand as it was written: its shorthand's name and value,
/// for a tool to show; `None` for an ordinary value.
#[must_use]
pub fn written(value: &str) -> Option<(&str, &str)> {
    value.strip_prefix(PENDING)?.split_once('\u{2}')
}

/// The longhands `name: value` stands for, or `None` when it is not a
/// shorthand (or cannot be split yet).
#[must_use]
pub fn expand(name: &str, value: &str) -> Option<Vec<(&'static str, String)>> {
    if value.contains("var(") {
        return None;
    }
    if name == "flex" {
        return flex(value);
    }
    if let Some((_, sides)) = BORDERS.iter().find(|(shorthand, _)| *shorthand == name) {
        return border(sides, value);
    }
    let (_, longhands) = SIDED.iter().find(|(shorthand, _)| *shorthand == name)?;
    let sides = split_sides(value)?;
    Some(
        longhands
            .iter()
            .copied()
            .zip(sides.map(str::to_owned))
            .collect(),
    )
}

/// `border` and `border-top` as CSS reads them: a width, a style and a
/// color, each at most once and in any order. What is left out is reset to
/// its initial value, as in CSS: `medium`, `none` and `currentcolor`, so a
/// border with no style draws nothing.
fn border(sides: &[&str], value: &str) -> Option<Vec<(&'static str, String)>> {
    let (mut width, mut style, mut color) = (None, None, None);
    for word in words(value) {
        let slot = if BORDER_STYLES.contains(&word) {
            &mut style
        } else if is_border_width(word) {
            &mut width
        } else {
            &mut color
        };
        if slot.replace(word).is_some() {
            return None;
        }
    }
    let width = width.unwrap_or("medium");
    let style = style.unwrap_or("none");
    let color = color.unwrap_or("currentcolor");
    let mut longhands = Vec::new();
    for side in sides {
        for (part, value) in [("width", width), ("style", style), ("color", color)] {
            let name = SIDED
                .iter()
                .find(|(shorthand, _)| shorthand.ends_with(part) && shorthand.starts_with("border"))
                .and_then(|(_, longhands)| longhands.iter().find(|name| name.contains(side)))?;
            longhands.push((*name, value.to_owned()));
        }
    }
    Some(longhands)
}

/// Whether a border word is its width: a keyword, or a length.
fn is_border_width(word: &str) -> bool {
    matches!(word, "thin" | "medium" | "thick")
        || word.starts_with(|c: char| c.is_ascii_digit() || c == '.')
        || ["calc(", "min(", "max(", "clamp("]
            .iter()
            .any(|function| word.starts_with(function))
}

/// `flex` as CSS reads it: `none`, `auto`, or a grow factor, then optionally
/// a shrink factor, then optionally a basis. A lone number means a basis of
/// zero, so `flex: 1` children share a line equally whatever their sizes.
fn flex(value: &str) -> Option<Vec<(&'static str, String)>> {
    let (grow, shrink, basis) = match value.trim() {
        "none" => ("0", "0", "auto"),
        "auto" => ("1", "1", "auto"),
        "initial" => ("0", "1", "auto"),
        other => {
            let parts: Vec<&str> = words(other);
            let number = |text: &str| text.parse::<f32>().is_ok();
            match parts.as_slice() {
                [grow] if number(grow) => (*grow, "1", "0"),
                [basis] => ("1", "1", *basis),
                [grow, shrink] if number(grow) && number(shrink) => (*grow, *shrink, "0"),
                [grow, basis] if number(grow) => (*grow, "1", *basis),
                [grow, shrink, basis] if number(grow) && number(shrink) => (*grow, *shrink, *basis),
                _ => return None,
            }
        }
    };
    Some(vec![
        ("flex-grow", grow.to_owned()),
        ("flex-shrink", shrink.to_owned()),
        ("flex-basis", basis.to_owned()),
    ])
}

/// A value's words: split at whitespace, except inside parentheses, so
/// `calc(1vw + 4px) 8px` is two words, as CSS reads it.
#[must_use]
pub fn words(value: &str) -> Vec<&str> {
    let mut words = Vec::new();
    let mut depth = 0_usize;
    let mut start = None;
    for (at, c) in value.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            _ => {}
        }
        if c.is_whitespace() && depth == 0 {
            if let Some(from) = start.take() {
                words.push(&value[from..at]);
            }
        } else if start.is_none() {
            start = Some(at);
        }
    }
    if let Some(from) = start {
        words.push(&value[from..]);
    }
    words
}

/// One to four values as top, right, bottom, left, the way CSS reads them:
/// one is every side, two are vertical then horizontal, three are top, the
/// sides, then bottom.
#[must_use]
pub fn split_sides(value: &str) -> Option<[&str; 4]> {
    let parts: Vec<&str> = words(value);
    match parts.as_slice() {
        [all] => Some([all, all, all, all]),
        [vertical, horizontal] => Some([vertical, horizontal, vertical, horizontal]),
        [top, horizontal, bottom] => Some([top, horizontal, bottom, horizontal]),
        [top, right, bottom, left] => Some([top, right, bottom, left]),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::{expand, split_sides, words};

    #[test]
    fn words_keep_parentheses_whole() {
        assert_eq!(
            words("calc(1vw + 4px)  8px calc(2 * (3px - 1px))"),
            ["calc(1vw + 4px)", "8px", "calc(2 * (3px - 1px))"]
        );
        assert_eq!(
            split_sides("calc(100% - 4px) 2px"),
            Some(["calc(100% - 4px)", "2px", "calc(100% - 4px)", "2px"])
        );
    }

    #[test]
    fn one_to_four_values_read_as_css_reads_them() {
        assert_eq!(split_sides("1px"), Some(["1px"; 4]));
        assert_eq!(split_sides("1px 2px"), Some(["1px", "2px", "1px", "2px"]));
        assert_eq!(
            split_sides("1px 2px 3px"),
            Some(["1px", "2px", "3px", "2px"])
        );
        assert_eq!(
            split_sides("1px 2px 3px 4px"),
            Some(["1px", "2px", "3px", "4px"])
        );
        assert_eq!(split_sides("1px 2px 3px 4px 5px"), None);
    }

    #[test]
    fn padding_becomes_four_longhands_and_a_variable_waits() {
        let expanded = expand("padding", "4px 8px").expect("padding is sided");
        assert_eq!(expanded[0], ("padding-top", "4px".to_owned()));
        assert_eq!(expanded[3], ("padding-left", "8px".to_owned()));
        assert_eq!(expand("padding", "var(--gap)"), None);
        assert_eq!(expand("width", "4px"), None);
    }

    #[test]
    fn a_border_shorthand_sets_each_side_and_resets_what_it_leaves_out() {
        let all = expand("border", "2px solid #fff").expect("border expands");
        assert_eq!(all.len(), 12);
        assert!(all.contains(&("border-left-color", "#fff".to_owned())));
        let bottom = expand("border-bottom", "#123 1px").expect("one side");
        assert_eq!(
            bottom,
            vec![
                ("border-bottom-width", "1px".to_owned()),
                ("border-bottom-style", "none".to_owned()),
                ("border-bottom-color", "#123".to_owned()),
            ]
        );
        assert_eq!(expand("border", "1px 2px"), None);
        let widths = expand("border-width", "1px 2px").expect("sided");
        assert_eq!(widths[1], ("border-right-width", "2px".to_owned()));
    }

    #[test]
    fn a_shorthand_waiting_for_var_settles_into_its_part() {
        let waiting = super::pending("border", "2px solid var(--edge)").expect("a shorthand");
        let (name, value) = &waiting[2];
        assert_eq!(*name, "border-top-color");
        let substituted = value.replace("var(--edge)", "#fff");
        assert_eq!(
            super::settle(name, &substituted),
            Some(Some("#fff".to_owned()))
        );
        assert_eq!(super::settle(name, "#fff"), None);
    }

    #[test]
    fn flex_reads_as_css_reads_it() {
        let read = |value: &str| -> Vec<String> {
            expand("flex", value)
                .expect("flex expands")
                .into_iter()
                .map(|(_, value)| value)
                .collect()
        };
        assert_eq!(read("1"), ["1", "1", "0"]);
        assert_eq!(read("2 0"), ["2", "0", "0"]);
        assert_eq!(read("1 200px"), ["1", "1", "200px"]);
        assert_eq!(read("0 0 50%"), ["0", "0", "50%"]);
        assert_eq!(read("none"), ["0", "0", "auto"]);
        assert_eq!(read("auto"), ["1", "1", "auto"]);
        assert_eq!(expand("flex", "1 2 3 4"), None);
    }
}
