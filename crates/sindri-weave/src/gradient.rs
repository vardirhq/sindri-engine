//! `background: linear-gradient(...)` and `radial-gradient(...)`.
//!
//! Written to the shape's `gradient`, with its first stop as the flat
//! `fill` too, so anything that reads one colour off a shape still reads a
//! sensible one. Stop positions are filled in as CSS fills them: the first
//! at the start, the last at the end, the rest spread evenly between, and
//! none before the one ahead of it.

use crate::colors::{color, srgb};

/// The most stops the renderer draws.
const MAX_STOPS: usize = 3;

/// A background: a colour, or a gradient and the colour it falls back to.
pub(crate) enum Background {
    Color([f32; 4]),
    Gradient {
        payload: serde_json::Value,
        fallback: [f32; 4],
    },
}

pub(crate) fn background(value: &str) -> Option<Background> {
    let value = value.trim();
    let lower = value.to_ascii_lowercase();
    if let Some(arguments) = function(&lower, "linear-gradient") {
        return linear(arguments);
    }
    if let Some(arguments) = function(&lower, "radial-gradient") {
        return radial(arguments);
    }
    color(value).map(Background::Color)
}

fn function<'a>(value: &'a str, name: &str) -> Option<&'a str> {
    value
        .strip_prefix(name)?
        .trim_start()
        .strip_prefix('(')?
        .strip_suffix(')')
}

/// Arguments split at the commas outside parentheses.
fn split(arguments: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let (mut depth, mut start) = (0_i32, 0);
    for (at, c) in arguments.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => depth -= 1,
            ',' if depth == 0 => {
                parts.push(arguments[start..at].trim());
                start = at + 1;
            }
            _ => {}
        }
    }
    parts.push(arguments[start..].trim());
    parts
}

fn linear(arguments: &str) -> Option<Background> {
    let parts = split(arguments);
    let (angle, stops) = match direction(parts.first()?) {
        Some(angle) => (angle, &parts[1..]),
        None => (std::f32::consts::PI, &parts[..]),
    };
    finish("linear", angle, [0.5, 0.5], stops)
}

/// A linear gradient's direction in radians, or `None` if the first
/// argument is a stop instead.
fn direction(first: &str) -> Option<f32> {
    if let Some(side) = first.strip_prefix("to ") {
        return match side.trim() {
            "top" => Some(0.0),
            "right" => Some(90_f32.to_radians()),
            "bottom" => Some(180_f32.to_radians()),
            "left" => Some(270_f32.to_radians()),
            // A corner's angle depends on the box's proportions, which are
            // not known until it is laid out.
            _ => Some(f32::NAN),
        };
    }
    for (unit, radians) in [
        ("deg", 1_f32.to_radians()),
        ("grad", std::f32::consts::PI / 200.0),
        ("rad", 1.0),
        ("turn", std::f32::consts::TAU),
    ] {
        if let Some(number) = first.strip_suffix(unit)
            && let Ok(number) = number.trim().parse::<f32>()
        {
            return Some(number * radians);
        }
    }
    None
}

fn radial(arguments: &str) -> Option<Background> {
    let parts = split(arguments);
    let first = parts.first()?;
    // A shape, a size and a position come first when they are given. Only
    // the default size is drawn: out to the farthest corner.
    let (shape, at) = match first.split_once(" at ") {
        Some((shape, at)) => (shape, Some(at)),
        None => match first.trim().strip_prefix("at ") {
            Some(at) => ("", Some(at)),
            None => (first.trim(), None),
        },
    };
    let is_shape = shape
        .split_whitespace()
        .all(|word| matches!(word, "circle" | "ellipse" | "farthest-corner"));
    if !is_shape {
        return finish("ellipse", 0.0, [0.5, 0.5], &parts);
    }
    let kind = if shape.split_whitespace().any(|word| word == "circle") {
        "circle"
    } else {
        "ellipse"
    };
    let at = match at {
        Some(at) => position(at)?,
        None => [0.5, 0.5],
    };
    finish(kind, 0.0, at, &parts[1..])
}

/// A CSS `<position>` given as keywords or percentages: where across and
/// down, as shares of the box. One value leaves the other centred.
fn position(text: &str) -> Option<[f32; 2]> {
    let words: Vec<&str> = text.split_whitespace().collect();
    let read = |word: &str| match word {
        "left" | "top" => Some(0.0),
        "center" => Some(0.5),
        "right" | "bottom" => Some(1.0),
        other => percent(other),
    };
    match words.as_slice() {
        [one] => match *one {
            "top" | "bottom" => Some([0.5, read(one)?]),
            _ => Some([read(one)?, 0.5]),
        },
        // Keywords may come vertical first: `top left`.
        [a, b] if matches!(*a, "top" | "bottom") || matches!(*b, "left" | "right") => {
            Some([read(b)?, read(a)?])
        }
        [a, b] => Some([read(a)?, read(b)?]),
        _ => None,
    }
}

fn finish(kind: &str, angle: f32, at: [f32; 2], stops: &[&str]) -> Option<Background> {
    if !angle.is_finite() || stops.len() < 2 || stops.len() > MAX_STOPS {
        return None;
    }
    let mut read = Vec::new();
    for stop in stops {
        let words = weave::shorthand::words(stop);
        let (colour, position) = match words.as_slice() {
            [colour] => (*colour, None),
            [colour, position] => (*colour, Some(percent(position)?)),
            _ => return None,
        };
        read.push((srgb(colour)?, position));
    }
    let positions = positions(&read.iter().map(|(_, at)| *at).collect::<Vec<_>>());
    let fallback = color(weave::shorthand::words(stops[0]).first()?)?;
    let stops: Vec<serde_json::Value> = read
        .iter()
        .zip(positions)
        .map(|((colour, _), at)| {
            serde_json::json!([colour[0], colour[1], colour[2], colour[3], at])
        })
        .collect();
    Some(Background::Gradient {
        payload: serde_json::json!({ "kind": kind, "angle": angle, "stops": stops, "at": at }),
        fallback,
    })
}

fn percent(text: &str) -> Option<f32> {
    let number = text.trim().strip_suffix('%')?.trim().parse::<f32>().ok()?;
    number.is_finite().then_some(number / 100.0)
}

/// CSS's fix-up of stop positions: the ends default to the ends, a stop
/// before the one ahead of it moves up to it, and runs left out are spread
/// evenly between the stops either side.
fn positions(given: &[Option<f32>]) -> Vec<f32> {
    let last = given.len().saturating_sub(1);
    let mut at: Vec<Option<f32>> = given.to_vec();
    if at.first().is_some_and(Option::is_none) {
        at[0] = Some(0.0);
    }
    if at.get(last).is_some_and(Option::is_none) {
        at[last] = Some(1.0);
    }
    let mut highest = f32::MIN;
    for position in at.iter_mut().flatten() {
        highest = highest.max(*position);
        *position = highest;
    }
    let mut resolved = vec![0.0; at.len()];
    let mut index = 0;
    while index < at.len() {
        if let Some(position) = at[index] {
            resolved[index] = position;
            index += 1;
            continue;
        }
        let before = resolved[index - 1];
        let next = (index..at.len())
            .find(|ahead| at[*ahead].is_some())
            .unwrap_or(last);
        let after = at[next].unwrap_or(1.0);
        let gaps = (next - index + 1) as f32;
        for (step, slot) in (index..next).enumerate() {
            resolved[slot] = before + (after - before) * (step + 1) as f32 / gaps;
        }
        index = next;
    }
    resolved
}

#[cfg(test)]
mod tests {
    use super::{Background, background, position, positions};

    #[test]
    fn stops_are_placed_as_css_places_them() {
        assert_eq!(positions(&[None, None, None]), vec![0.0, 0.5, 1.0]);
        assert_eq!(
            positions(&[None, Some(0.8), Some(0.4)]),
            vec![0.0, 0.8, 0.8]
        );
    }

    #[test]
    fn gradients_read_with_their_directions_and_fallbacks() {
        let Some(Background::Gradient { payload, .. }) =
            background("linear-gradient(90deg, rgba(217, 164, 65, 0.18), rgba(217, 164, 65, 1))")
        else {
            panic!("a linear gradient");
        };
        assert_eq!(payload["kind"], "linear");
        let angle = payload["angle"].as_f64().expect("angle");
        assert!((angle - std::f64::consts::FRAC_PI_2).abs() < 1e-3);
        assert_eq!(payload["stops"][1][4], 1.0);
        let Some(Background::Gradient { payload, .. }) =
            background("radial-gradient(ellipse at center, #241a12 0%, #0d0a08 70%)")
        else {
            panic!("a radial gradient");
        };
        assert_eq!(payload["kind"], "ellipse");
        assert!((payload["stops"][1][4].as_f64().expect("at") - 0.7).abs() < 1e-6);
        let Some(Background::Gradient { payload, .. }) =
            background("radial-gradient(circle at 40% 35%, #c08a5a, #3a2618)")
        else {
            panic!("a placed circle");
        };
        assert_eq!(payload["kind"], "circle");
        let at = &payload["at"];
        assert!((at[0].as_f64().expect("x") - 0.4).abs() < 1e-6);
        assert!((at[1].as_f64().expect("y") - 0.35).abs() < 1e-6);
        assert_eq!(position("top left"), Some([0.0, 0.0]));
        assert_eq!(position("bottom"), Some([0.5, 1.0]));
        assert!(background("linear-gradient(to top right, red, blue)").is_none());
        assert!(matches!(background("#fff"), Some(Background::Color(_))));
    }
}
