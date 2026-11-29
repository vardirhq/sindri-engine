//! CSS colours: every spelling a stylesheet from the web uses.
//!
//! Hex in three, four, six or eight digits; `rgb()`/`rgba()` and
//! `hsl()`/`hsla()` with commas or with spaces and a `/` before the alpha,
//! numbers or percentages; `transparent`; and the named colours. Answered in
//! the renderer's linear space, alpha left as written.

/// A CSS colour as linear red, green, blue and alpha, or `None` if it is not
/// one.
pub(crate) fn color(value: &str) -> Option<[f32; 4]> {
    let srgb = srgb(value)?;
    Some([
        to_linear(srgb[0]),
        to_linear(srgb[1]),
        to_linear(srgb[2]),
        srgb[3],
    ])
}

/// A CSS colour as it is written: sRGB-encoded channels from zero to one,
/// and alpha.
pub(crate) fn srgb(value: &str) -> Option<[f32; 4]> {
    let value = value.trim();
    let lower = value.to_ascii_lowercase();
    if let Some(hex) = lower.strip_prefix('#') {
        return hex_color(hex);
    }
    if let Some((name, arguments)) = lower.split_once('(') {
        let arguments = arguments.strip_suffix(')')?;
        return match name.trim() {
            "rgb" | "rgba" => rgb(arguments),
            "hsl" | "hsla" => hsl(arguments),
            _ => None,
        };
    }
    if lower == "transparent" {
        return Some([0.0; 4]);
    }
    let hex = NAMED
        .iter()
        .find(|(name, _)| *name == lower)
        .map(|(_, hex)| *hex)?;
    hex_color(hex)
}

fn hex_color(hex: &str) -> Option<[f32; 4]> {
    let digit = |byte: u8| char::from(byte).to_digit(16).map(|digit| digit as u8);
    let bytes = hex.as_bytes();
    let mut channels = [255_u8; 4];
    match bytes.len() {
        3 | 4 => {
            for (index, byte) in bytes.iter().enumerate() {
                channels[index] = digit(*byte)? * 17;
            }
        }
        6 | 8 => {
            for (index, pair) in bytes.chunks_exact(2).enumerate() {
                channels[index] = digit(pair[0])? * 16 + digit(pair[1])?;
            }
        }
        _ => return None,
    }
    Some(channels.map(|channel| f32::from(channel) / 255.0))
}

/// A function's arguments: three, then an optional alpha, separated by
/// commas or by spaces with a `/` before the alpha.
fn arguments(text: &str) -> Option<([&str; 3], Option<&str>)> {
    let parts: Vec<&str> = if text.contains(',') {
        text.split(',').map(str::trim).collect()
    } else {
        let (colour, alpha) = match text.split_once('/') {
            Some((colour, alpha)) => (colour, Some(alpha.trim())),
            None => (text, None),
        };
        let mut parts: Vec<&str> = colour.split_whitespace().collect();
        parts.extend(alpha);
        parts
    };
    match parts.as_slice() {
        [a, b, c] => Some(([a, b, c], None)),
        [a, b, c, alpha] => Some(([a, b, c], Some(alpha))),
        _ => None,
    }
}

/// A number, or a percentage of `whole`.
fn number(text: &str, whole: f32) -> Option<f32> {
    let text = text.trim();
    let value = match text.strip_suffix('%') {
        Some(percent) => percent.trim().parse::<f32>().ok()? / 100.0 * whole,
        None => text.parse::<f32>().ok()?,
    };
    value.is_finite().then_some(value)
}

fn alpha(text: Option<&str>) -> Option<f32> {
    text.map_or(Some(1.0), |text| number(text, 1.0))
        .map(|alpha| alpha.clamp(0.0, 1.0))
}

fn rgb(text: &str) -> Option<[f32; 4]> {
    let ([red, green, blue], opacity) = arguments(text)?;
    let channel = |text: &str| number(text, 255.0).map(|value| (value / 255.0).clamp(0.0, 1.0));
    Some([
        channel(red)?,
        channel(green)?,
        channel(blue)?,
        alpha(opacity)?,
    ])
}

fn hsl(text: &str) -> Option<[f32; 4]> {
    let ([hue, saturation, lightness], opacity) = arguments(text)?;
    let hue = hue.trim();
    let degrees = if let Some(turns) = hue.strip_suffix("turn") {
        turns.trim().parse::<f32>().ok()? * 360.0
    } else if let Some(radians) = hue.strip_suffix("rad") {
        radians.trim().parse::<f32>().ok()?.to_degrees()
    } else {
        hue.strip_suffix("deg")
            .unwrap_or(hue)
            .trim()
            .parse::<f32>()
            .ok()?
    };
    let saturation = number(saturation, 100.0)?.clamp(0.0, 100.0) / 100.0;
    let lightness = number(lightness, 100.0)?.clamp(0.0, 100.0) / 100.0;
    // CSS Color 4's hsl-to-rgb.
    let channel = |n: f32| {
        let k = (n + degrees.rem_euclid(360.0) / 30.0) % 12.0;
        let a = saturation * lightness.min(1.0 - lightness);
        lightness - a * (k - 3.0).min(9.0 - k).clamp(-1.0, 1.0)
    };
    Some([channel(0.0), channel(8.0), channel(4.0), alpha(opacity)?])
}

/// sRGB-encoded to linear, as the renderer blends.
pub(crate) fn to_linear(encoded: f32) -> f32 {
    if encoded <= 0.040_45 {
        encoded / 12.92
    } else {
        ((encoded + 0.055) / 1.055).powf(2.4)
    }
}

/// CSS's named colours.
const NAMED: [(&str, &str); 148] = [
    ("aliceblue", "f0f8ff"),
    ("antiquewhite", "faebd7"),
    ("aqua", "00ffff"),
    ("aquamarine", "7fffd4"),
    ("azure", "f0ffff"),
    ("beige", "f5f5dc"),
    ("bisque", "ffe4c4"),
    ("black", "000000"),
    ("blanchedalmond", "ffebcd"),
    ("blue", "0000ff"),
    ("blueviolet", "8a2be2"),
    ("brown", "a52a2a"),
    ("burlywood", "deb887"),
    ("cadetblue", "5f9ea0"),
    ("chartreuse", "7fff00"),
    ("chocolate", "d2691e"),
    ("coral", "ff7f50"),
    ("cornflowerblue", "6495ed"),
    ("cornsilk", "fff8dc"),
    ("crimson", "dc143c"),
    ("cyan", "00ffff"),
    ("darkblue", "00008b"),
    ("darkcyan", "008b8b"),
    ("darkgoldenrod", "b8860b"),
    ("darkgray", "a9a9a9"),
    ("darkgreen", "006400"),
    ("darkgrey", "a9a9a9"),
    ("darkkhaki", "bdb76b"),
    ("darkmagenta", "8b008b"),
    ("darkolivegreen", "556b2f"),
    ("darkorange", "ff8c00"),
    ("darkorchid", "9932cc"),
    ("darkred", "8b0000"),
    ("darksalmon", "e9967a"),
    ("darkseagreen", "8fbc8f"),
    ("darkslateblue", "483d8b"),
    ("darkslategray", "2f4f4f"),
    ("darkslategrey", "2f4f4f"),
    ("darkturquoise", "00ced1"),
    ("darkviolet", "9400d3"),
    ("deeppink", "ff1493"),
    ("deepskyblue", "00bfff"),
    ("dimgray", "696969"),
    ("dimgrey", "696969"),
    ("dodgerblue", "1e90ff"),
    ("firebrick", "b22222"),
    ("floralwhite", "fffaf0"),
    ("forestgreen", "228b22"),
    ("fuchsia", "ff00ff"),
    ("gainsboro", "dcdcdc"),
    ("ghostwhite", "f8f8ff"),
    ("gold", "ffd700"),
    ("goldenrod", "daa520"),
    ("gray", "808080"),
    ("green", "008000"),
    ("greenyellow", "adff2f"),
    ("grey", "808080"),
    ("honeydew", "f0fff0"),
    ("hotpink", "ff69b4"),
    ("indianred", "cd5c5c"),
    ("indigo", "4b0082"),
    ("ivory", "fffff0"),
    ("khaki", "f0e68c"),
    ("lavender", "e6e6fa"),
    ("lavenderblush", "fff0f5"),
    ("lawngreen", "7cfc00"),
    ("lemonchiffon", "fffacd"),
    ("lightblue", "add8e6"),
    ("lightcoral", "f08080"),
    ("lightcyan", "e0ffff"),
    ("lightgoldenrodyellow", "fafad2"),
    ("lightgray", "d3d3d3"),
    ("lightgreen", "90ee90"),
    ("lightgrey", "d3d3d3"),
    ("lightpink", "ffb6c1"),
    ("lightsalmon", "ffa07a"),
    ("lightseagreen", "20b2aa"),
    ("lightskyblue", "87cefa"),
    ("lightslategray", "778899"),
    ("lightslategrey", "778899"),
    ("lightsteelblue", "b0c4de"),
    ("lightyellow", "ffffe0"),
    ("lime", "00ff00"),
    ("limegreen", "32cd32"),
    ("linen", "faf0e6"),
    ("magenta", "ff00ff"),
    ("maroon", "800000"),
    ("mediumaquamarine", "66cdaa"),
    ("mediumblue", "0000cd"),
    ("mediumorchid", "ba55d3"),
    ("mediumpurple", "9370db"),
    ("mediumseagreen", "3cb371"),
    ("mediumslateblue", "7b68ee"),
    ("mediumspringgreen", "00fa9a"),
    ("mediumturquoise", "48d1cc"),
    ("mediumvioletred", "c71585"),
    ("midnightblue", "191970"),
    ("mintcream", "f5fffa"),
    ("mistyrose", "ffe4e1"),
    ("moccasin", "ffe4b5"),
    ("navajowhite", "ffdead"),
    ("navy", "000080"),
    ("oldlace", "fdf5e6"),
    ("olive", "808000"),
    ("olivedrab", "6b8e23"),
    ("orange", "ffa500"),
    ("orangered", "ff4500"),
    ("orchid", "da70d6"),
    ("palegoldenrod", "eee8aa"),
    ("palegreen", "98fb98"),
    ("paleturquoise", "afeeee"),
    ("palevioletred", "db7093"),
    ("papayawhip", "ffefd5"),
    ("peachpuff", "ffdab9"),
    ("peru", "cd853f"),
    ("pink", "ffc0cb"),
    ("plum", "dda0dd"),
    ("powderblue", "b0e0e6"),
    ("purple", "800080"),
    ("rebeccapurple", "663399"),
    ("red", "ff0000"),
    ("rosybrown", "bc8f8f"),
    ("royalblue", "4169e1"),
    ("saddlebrown", "8b4513"),
    ("salmon", "fa8072"),
    ("sandybrown", "f4a460"),
    ("seagreen", "2e8b57"),
    ("seashell", "fff5ee"),
    ("sienna", "a0522d"),
    ("silver", "c0c0c0"),
    ("skyblue", "87ceeb"),
    ("slateblue", "6a5acd"),
    ("slategray", "708090"),
    ("slategrey", "708090"),
    ("snow", "fffafa"),
    ("springgreen", "00ff7f"),
    ("steelblue", "4682b4"),
    ("tan", "d2b48c"),
    ("teal", "008080"),
    ("thistle", "d8bfd8"),
    ("tomato", "ff6347"),
    ("turquoise", "40e0d0"),
    ("violet", "ee82ee"),
    ("wheat", "f5deb3"),
    ("white", "ffffff"),
    ("whitesmoke", "f5f5f5"),
    ("yellow", "ffff00"),
    ("yellowgreen", "9acd32"),
];

#[cfg(test)]
mod tests {
    use super::srgb;

    fn close(a: [f32; 4], b: [f32; 4]) -> bool {
        a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-3)
    }

    #[test]
    fn every_spelling_of_one_colour_agrees() {
        let expected = [217.0 / 255.0, 164.0 / 255.0, 65.0 / 255.0, 0.55];
        for spelling in [
            "rgba(217, 164, 65, 0.55)",
            "rgb(217 164 65 / 55%)",
            "RGB(217,164,65,.55)",
            "#d9a4418c",
        ] {
            let read = srgb(spelling).unwrap_or_else(|| panic!("{spelling}"));
            assert!(
                close(read, [expected[0], expected[1], expected[2], read[3]]),
                "{spelling}"
            );
            assert!((read[3] - 0.55).abs() < 0.01, "{spelling}");
        }
    }

    #[test]
    fn hsl_and_names_read_as_css_reads_them() {
        assert!(close(
            srgb("hsl(120, 100%, 25%)").expect("hsl"),
            [0.0, 0.5, 0.0, 1.0]
        ));
        assert!(close(
            srgb("hsl(0deg 0% 100% / 0.5)").expect("hsl"),
            [1.0, 1.0, 1.0, 0.5]
        ));
        assert!(close(
            srgb("rebeccapurple").expect("named"),
            srgb("#663399").expect("hex")
        ));
        assert_eq!(srgb("not-a-colour"), None);
    }
}
