//
//  Zoba
//  css.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Reads the bits of CSS that agents and people write from habit, such as
//! `linear-gradient(135deg, #2F9E80, #17231F)` and `0 4px 16px #0002`.

use serde_json::{Value as Json, json};

/// Splits at `separator`, but not inside brackets.
pub(crate) fn split(text: &str, separator: char) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut depth = 0usize;
    let mut from = 0;
    for (at, letter) in text.char_indices() {
        match letter {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            _ if letter == separator && depth == 0 => {
                parts.push(text[from..at].trim());
                from = at + letter.len_utf8();
            }
            _ => {}
        }
    }
    parts.push(text[from..].trim());
    parts.retain(|part| !part.is_empty());
    parts
}

fn number(text: &str) -> Option<f64> {
    text.trim()
        .parse::<f64>()
        .ok()
        .filter(|number| number.is_finite())
}

/// A length in pixels. One `em` is `em` pixels, and one `rem` is 16.
pub(crate) fn length(text: &str, em: f64) -> Option<f64> {
    let text = text.trim();
    let units = [("px", 1.0), ("rem", 16.0), ("em", em), ("pt", 4.0 / 3.0)];
    units
        .iter()
        .find_map(|(unit, size)| {
            text.strip_suffix(unit)
                .and_then(number)
                .map(|count| count * size)
        })
        .or_else(|| number(text))
}

/// A fraction, written as `0.5` or `50%`.
pub(crate) fn fraction(text: &str) -> Option<f64> {
    match text.trim().strip_suffix('%') {
        Some(percent) => number(percent).map(|percent| percent / 100.0),
        None => number(text),
    }
}

/// An angle in degrees.
pub(crate) fn angle(text: &str) -> Option<f64> {
    let text = text.trim();
    let units = [
        ("deg", 1.0),
        ("grad", 0.9),
        ("rad", 180.0 / std::f64::consts::PI),
        ("turn", 360.0),
    ];
    units
        .iter()
        .find_map(|(unit, size)| {
            text.strip_suffix(unit)
                .and_then(number)
                .map(|count| count * size)
        })
        .or_else(|| number(text))
}

/// Where a gradient at a CSS angle starts and ends, as fractions of a box.
///
/// CSS makes the line just long enough for the corners to get the first and
/// last colours.
#[must_use]
pub fn gradient_line(angle: f64, (w, h): (f64, f64)) -> ([f64; 2], [f64; 2]) {
    let (sin, cos) = angle.to_radians().sin_cos();
    let (w, h) = (w.max(1e-6), h.max(1e-6));
    let half = f64::midpoint((w * sin).abs(), (h * cos).abs());
    let (x, y) = (sin * half / w, cos * half / h);
    ([0.5 - x, 0.5 + y], [0.5 + x, 0.5 - y])
}

/// Where a gradient starts and ends when it is worked out on a square, which is
/// then stretched over the box. Its middle and length are fractions of the box.
#[must_use]
pub fn stretched_line(angle: f64, middle: [f64; 2], length: f64) -> ([f64; 2], [f64; 2]) {
    let (sin, cos) = angle.to_radians().sin_cos();
    let ([x, y], half) = (middle, length / 2.0);
    (
        [x - sin * half, y + cos * half],
        [x + sin * half, y - cos * half],
    )
}

/// The colours of a gradient. Those without a place are spread between their
/// neighbours.
fn stops(parts: &[&str]) -> Option<Json> {
    let mut stops: Vec<(String, Option<f64>)> = Vec::new();
    for part in parts {
        let words = split(part, ' ');
        let (places, color): (Vec<&str>, Vec<&str>) = words
            .iter()
            .partition(|word| word.ends_with('%') && fraction(word).is_some());
        if color.is_empty() {
            // A hint about where the middle colour falls, which only bends
            // the blend a little.
            continue;
        }
        let color = color.join(" ");
        if places.is_empty() {
            stops.push((color, None));
        } else {
            stops.extend(places.iter().map(|place| (color.clone(), fraction(place))));
        }
    }
    let spread = spread(&stops.iter().map(|(_, at)| *at).collect::<Vec<_>>());
    (!stops.is_empty()).then(|| {
        stops
            .iter()
            .zip(spread)
            .map(|((color, _), at)| json!([color, at]))
            .collect()
    })
}

/// Fills in the places that weren't given, as CSS does.
pub(crate) fn spread(places: &[Option<f64>]) -> Vec<f64> {
    let last = places.len().saturating_sub(1);
    let mut known: Vec<(usize, f64)> = Vec::new();
    for (index, place) in places.iter().enumerate() {
        let place = place
            .or(if index == 0 { Some(0.0) } else { None })
            .or(if index == last { Some(1.0) } else { None });
        if let Some(place) = place {
            // Places never go backwards.
            let least = known
                .last()
                .map_or(f64::NEG_INFINITY, |(_, before)| *before);
            known.push((index, place.max(least)));
        }
    }
    let mut spread = Vec::with_capacity(places.len());
    for pair in known.windows(2) {
        let ((from, start), (to, end)) = (pair[0], pair[1]);
        #[expect(clippy::cast_precision_loss, reason = "a gradient has few colours")]
        spread.extend(
            (from..to)
                .map(|index| start + (end - start) * (index - from) as f64 / (to - from) as f64),
        );
    }
    spread.extend(known.last().map(|(_, place)| *place));
    spread
}

/// `at 50% 0%`, `at top left` and the like, as fractions of the box.
fn place(words: &[&str]) -> [f64; 2] {
    let mut at = [0.5, 0.5];
    for (next, word) in words.iter().enumerate() {
        match *word {
            "left" => at[0] = 0.0,
            "right" => at[0] = 1.0,
            "top" => at[1] = 0.0,
            "bottom" => at[1] = 1.0,
            "center" => {}
            other => {
                if let Some(value) = fraction(other).filter(|_| next < 2) {
                    at[next] = value;
                }
            }
        }
    }
    at
}

/// Reads a CSS gradient as a paint for a box of this size.
pub(crate) fn gradient(text: &str, size: (f64, f64)) -> Option<Json> {
    let text = text.trim();
    let text = text.strip_prefix("repeating-").unwrap_or(text);
    let (kind, rest) = text.split_once("-gradient(")?;
    let parts = split(rest.strip_suffix(')')?, ',');
    let first = parts.first()?.to_lowercase();
    match kind {
        "linear" => {
            let turned = match first.strip_prefix("to ") {
                Some(side) => Some(toward(side, size)),
                None => first
                    .starts_with(|letter: char| {
                        letter.is_ascii_digit() || letter == '-' || letter == '.'
                    })
                    .then(|| angle(&first))
                    .flatten(),
            };
            let colors = if turned.is_some() {
                &parts[1..]
            } else {
                &parts[..]
            };
            let (from, to) = gradient_line(turned.unwrap_or(180.0), size);
            Some(json!({"paint": "linear", "from": from, "to": to, "stops": stops(colors)?}))
        }
        "radial" => {
            let words = split(&first, ' ');
            let before = words
                .iter()
                .position(|word| *word == "at")
                .unwrap_or(words.len());
            let at = words.get(before + 1..).map_or([0.5, 0.5], place);
            // Sizes can be given outright, as Figma does when it copies CSS.
            let sizes: Vec<(f64, bool)> = words[..before]
                .iter()
                .filter_map(|word| {
                    fraction(word)
                        .filter(|_| word.ends_with('%'))
                        .map(|part| (part, true))
                        .or_else(|| length(word, 16.0).map(|px| (px, false)))
                })
                .collect();
            let shaped = before < words.len()
                || !sizes.is_empty()
                || words.iter().any(|word| {
                    matches!(
                        *word,
                        "circle"
                            | "ellipse"
                            | "closest-side"
                            | "farthest-side"
                            | "closest-corner"
                            | "farthest-corner"
                    )
                });
            let near = words.iter().any(|word| word.starts_with("closest"));
            let corner = !words.iter().any(|word| word.ends_with("-side"));
            let reach = |at: f64| {
                if near {
                    at.min(1.0 - at).abs()
                } else {
                    at.max(1.0 - at)
                }
            };
            let (mut rx, mut ry) = (reach(at[0]), reach(at[1]));
            let (w, h) = (size.0.max(1e-6), size.1.max(1e-6));
            if let Some(first) = sizes.first() {
                let part = |(value, relative): (f64, bool), side: f64| {
                    if relative { value } else { value / side }
                };
                (rx, ry) = (part(*first, w), part(*sizes.get(1).unwrap_or(first), h));
            } else if words.contains(&"circle") {
                let radius = match (corner, near) {
                    (true, _) => (rx * w).hypot(ry * h),
                    (false, true) => (rx * w).min(ry * h),
                    (false, false) => (rx * w).max(ry * h),
                };
                (rx, ry) = (radius / w, radius / h);
            } else if corner {
                (rx, ry) = (rx * std::f64::consts::SQRT_2, ry * std::f64::consts::SQRT_2);
            }
            let colors = if shaped { &parts[1..] } else { &parts[..] };
            Some(
                json!({"paint": "radial", "at": at, "size": [rx * 2.0, ry * 2.0], "stops": stops(colors)?}),
            )
        }
        "conic" => {
            let words = split(&first, ' ');
            let shaped = matches!(words.first(), Some(&("from" | "at")));
            let from = words
                .iter()
                .position(|word| *word == "from")
                .and_then(|at| words.get(at + 1))
                .and_then(|word| angle(word))
                .unwrap_or(0.0);
            let at = words
                .iter()
                .position(|word| *word == "at")
                .map_or([0.5, 0.5], |from| place(&words[from + 1..]));
            let colors = if shaped { &parts[1..] } else { &parts[..] };
            Some(json!({"paint": "angular", "at": at, "angle": from, "stops": stops(colors)?}))
        }
        _ => None,
    }
}

/// The angle that points at a side or corner. Corners take the box's shape
/// into account, so the colours meet along its other diagonal.
fn toward(side: &str, (w, h): (f64, f64)) -> f64 {
    let has = |word: &str| side.split_whitespace().any(|part| part == word);
    let up = h.max(1e-6).atan2(w.max(1e-6)).to_degrees();
    match (has("top"), has("right"), has("bottom"), has("left")) {
        (true, true, ..) => up,
        (_, true, true, _) => 180.0 - up,
        (.., true, true) => 180.0 + up,
        (true, _, _, true) => 360.0 - up,
        (true, ..) => 0.0,
        (_, true, ..) => 90.0,
        (.., true) => 270.0,
        _ => 180.0,
    }
}

/// Reads `0 4px 16px 0 rgba(0,0,0,.1), inset 0 1px #fff` as effects, with the
/// one CSS puts on top last.
pub(crate) fn shadows(text: &str) -> Option<Vec<Json>> {
    if matches!(text.trim(), "none" | "") {
        return Some(Vec::new());
    }
    let mut effects = Vec::new();
    for part in split(text, ',') {
        let mut lengths = Vec::new();
        let mut color = None;
        let mut inner = false;
        for word in split(part, ' ') {
            if word == "inset" {
                inner = true;
            } else if let Some(length) = length(word, 16.0) {
                lengths.push(length);
            } else if color.is_none() {
                color = Some(word);
            } else {
                return None;
            }
        }
        if !(2..=4).contains(&lengths.len()) {
            return None;
        }
        let length = |at: usize| lengths.get(at).copied().unwrap_or(0.0);
        let mut effect = json!({"effect": "shadow", "x": length(0), "y": length(1), "blur": length(2), "spread": length(3), "color": color.unwrap_or("#000000")});
        if inner {
            effect["inner"] = json!(true);
        }
        effects.push(effect);
    }
    effects.reverse();
    Some(effects)
}

/// Reads `1px solid #ddd` as a border.
pub(crate) fn border(text: &str) -> Option<Json> {
    let mut border = json!({});
    for word in split(text, ' ') {
        match word {
            "solid" => {}
            "thin" => border["width"] = json!(1),
            "medium" => border["width"] = json!(3),
            "thick" => border["width"] = json!(5),
            "dashed" => border["dash"] = json!([6, 4]),
            "dotted" => {
                border["dash"] = json!([0.1, 4]);
                border["cap"] = json!("round");
            }
            _ => match length(word, 16.0) {
                Some(width) => border["width"] = json!(width),
                None if border.get("paint").is_none() => border["paint"] = json!(word),
                None => return None,
            },
        }
    }
    border.get("paint").is_some().then_some(border)
}

/// The radius in `blur(12px)`.
pub(crate) fn blur(text: &str) -> Option<f64> {
    length(text.trim().strip_prefix("blur(")?.strip_suffix(')')?, 16.0)
}

/// The columns in `repeat(3, 1fr)` or `200px 1fr`.
pub(crate) fn columns(text: &str) -> Option<Json> {
    let mut columns = Vec::new();
    for word in split(text, ' ') {
        if let Some(inside) = word
            .strip_prefix("repeat(")
            .and_then(|rest| rest.strip_suffix(')'))
        {
            let (count, tracks) = inside.split_once(',')?;
            let count: usize = count
                .trim()
                .parse()
                .ok()
                .filter(|count| (1..=200).contains(count))?;
            let tracks = split(tracks, ' ')
                .into_iter()
                .map(column)
                .collect::<Option<Vec<Json>>>()?;
            columns.extend(std::iter::repeat_n(tracks, count).flatten());
        } else {
            columns.push(column(word)?);
        }
    }
    (!columns.is_empty()).then_some(Json::Array(columns))
}

fn column(word: &str) -> Option<Json> {
    match word {
        "auto" | "max-content" | "min-content" | "hug" => Some(json!("hug")),
        "fill" => Some(json!("1fr")),
        _ if word.starts_with("minmax(") => Some(json!("1fr")),
        _ if word.ends_with("fr") => number(word.trim_end_matches("fr")).map(|_| json!(word)),
        _ => length(word, 16.0).map(|width| json!(width)),
    }
}

#[cfg(test)]
#[path = "css_tests.rs"]
mod tests;
