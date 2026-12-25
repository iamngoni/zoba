//
//  Zoba
//  gradient.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Reads CSS gradients.
//!
//! Zoba blends colours by their sRGB numbers and has places from 0 to 1. What
//! CSS says beyond that, such as places in pixels, gradients that repeat, and
//! blends in Oklab, becomes more colours.

use serde_json::{Value as Json, json};
use zoba_file::{Color, Mix};

use super::{angle, fraction, length, split};

/// How many colours are put between two that don't blend by their numbers.
const BETWEEN: usize = 6;

/// The most colours a gradient that repeats becomes.
const MOST: usize = 240;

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

/// A place along something: a share of it, and so many pixels more.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Along {
    /// The share, from 0 to 1.
    pub share: f64,
    /// The pixels after that.
    pub more: f64,
}

impl Along {
    /// Reads `50%`, `12px` or `calc(100% - 12px)`.
    #[must_use]
    pub fn read(text: &str) -> Option<Self> {
        let text = text.trim();
        if let Some(sum) = text
            .strip_prefix("calc(")
            .and_then(|own| own.strip_suffix(')'))
        {
            let mut all = Self::default();
            let mut sign = 1.0;
            for part in split(sum, ' ') {
                match part {
                    "+" => sign = 1.0,
                    "-" => sign = -1.0,
                    _ => {
                        let own = Self::read(part)?;
                        all.share += own.share * sign;
                        all.more += own.more * sign;
                    }
                }
            }
            return Some(all);
        }
        let starts = |letter: char| letter.is_ascii_digit() || matches!(letter, '-' | '+' | '.');
        if !text.starts_with(starts) {
            return None;
        }
        if text.ends_with('%') {
            let share = fraction(text)?;
            return Some(Self { share, more: 0.0 });
        }
        let more = length(text, 16.0)?;
        Some(Self { share: 0.0, more })
    }

    /// Which share of something this long it is.
    #[must_use]
    pub fn of(self, whole: f64) -> f64 {
        self.share + self.more / whole.max(1e-6)
    }

    /// How many pixels it is of something this long.
    #[must_use]
    pub fn pixels(self, whole: f64) -> f64 {
        self.share.mul_add(whole, self.more)
    }
}

/// How the colours of a gradient blend, if it says so, and what else it says
/// about itself.
fn told(first: &str) -> (Option<Mix>, Vec<&str>) {
    let words = split(first, ' ');
    let Some(at) = words.iter().position(|word| *word == "in") else {
        return (None, words);
    };
    let mix = match words.get(at + 1).copied() {
        Some("srgb") => Mix::Srgb,
        Some("srgb-linear" | "display-p3-linear" | "xyz" | "xyz-d65" | "xyz-d50") => Mix::Linear,
        Some("oklch" | "lch" | "hsl" | "hwb") => Mix::Oklch,
        _ => Mix::Oklab,
    };
    let mut rest = words[..at].to_vec();
    let own = |word: &&&str| {
        !matches!(
            **word,
            "shorter" | "longer" | "increasing" | "decreasing" | "hue"
        )
    };
    rest.extend(words.iter().skip(at + 2).filter(own));
    (Some(mix), rest)
}

/// Whether a colour is written in a way that older browsers don't know. Such
/// colours blend as they look, unless a gradient says otherwise.
fn is_modern(color: &str) -> bool {
    ["oklab(", "oklch(", "lab(", "lch(", "color("]
        .iter()
        .any(|own| color.starts_with(own))
}

struct Stops {
    mix: Option<Mix>,
    /// How long the way from the first place to the last is, in pixels.
    whole: f64,
    is_round: bool,
    is_repeating: bool,
}

impl Stops {
    fn place(&self, word: &str) -> Option<f64> {
        if self.is_round {
            let unit = ["deg", "turn", "rad", "grad"]
                .iter()
                .any(|unit| word.ends_with(unit));
            if unit || word == "0" {
                return angle(word).map(|own| own / 360.0);
            }
        }
        Along::read(word).map(|own| own.of(self.whole))
    }

    /// The colours of a gradient. Those without a place are spread between
    /// their neighbours.
    fn read(&self, parts: &[&str]) -> Option<Json> {
        let mut stops: Vec<(String, Option<f64>)> = Vec::new();
        for part in parts {
            let words = split(part, ' ');
            let (mut places, mut color) = (Vec::new(), Vec::new());
            for word in words {
                match self.place(word) {
                    Some(place) => places.push(place),
                    None => color.push(word),
                }
            }
            if color.is_empty() {
                // A hint about where the middle colour falls, which only bends
                // the blend a little.
                continue;
            }
            let color = color.join(" ");
            if places.is_empty() {
                stops.push((color, None));
            } else {
                stops.extend(places.iter().map(|place| (color.clone(), Some(*place))));
            }
        }
        let spread = spread(&stops.iter().map(|(_, at)| *at).collect::<Vec<_>>());
        let mut stops: Vec<(String, f64)> = stops
            .into_iter()
            .zip(spread)
            .map(|((color, _), at)| (color, at))
            .collect();
        if stops.is_empty() || !stops.iter().all(|(color, _)| is_color(color)) {
            return None;
        }
        let mix = self.mix.unwrap_or_else(|| {
            let is_modern = stops.iter().any(|(color, _)| is_modern(color));
            if is_modern { Mix::Oklab } else { Mix::Srgb }
        });
        if mix != Mix::Srgb {
            stops = blended(&stops, mix);
        }
        if self.is_repeating {
            stops = repeated(stops);
        } else if stops.iter().any(|(_, at)| !(0.0..=1.0).contains(at)) {
            stops = within(&stops).unwrap_or(stops);
        }
        Some(stops.iter().map(|(color, at)| json!([color, at])).collect())
    }
}

/// Puts more colours between others, for a blend that isn't one of numbers.
fn blended(stops: &[(String, f64)], mix: Mix) -> Vec<(String, f64)> {
    let mut all = Vec::with_capacity(stops.len() * BETWEEN);
    for (at, (color, place)) in stops.iter().enumerate() {
        all.push((color.clone(), *place));
        let Some((next, end)) = stops.get(at + 1) else {
            break;
        };
        let read = |own: &str| own.parse::<Color>().ok();
        let (Some(from), Some(to)) = (read(color), read(next)) else {
            continue;
        };
        if from == to || end - place < 1e-6 {
            continue;
        }
        for step in 1..=BETWEEN {
            #[expect(clippy::cast_precision_loss, reason = "a handful")]
            let share = step as f64 / (BETWEEN + 1) as f64;
            #[expect(clippy::cast_possible_truncation, reason = "a share")]
            let own = from.toward(to, share as f32, mix);
            all.push((own.to_string(), place + (end - place) * share));
        }
    }
    all
}

/// Goes on with the same colours until both ends are reached.
fn repeated(stops: Vec<(String, f64)>) -> Vec<(String, f64)> {
    let (first, last) = (stops[0].1, stops[stops.len() - 1].1);
    let length = last - first;
    let times = (1.0 / length.max(1e-9)).ceil() + 1.0;
    #[expect(clippy::cast_precision_loss, reason = "a gradient has few colours")]
    let count = times * stops.len() as f64;
    #[expect(clippy::cast_precision_loss, reason = "a small number")]
    if length < 1e-6 || count > MOST as f64 {
        return within(&stops).unwrap_or(stops);
    }
    let mut start = first - (first / length).ceil() * length;
    let mut all = Vec::new();
    while start < 1.0 - 1e-9 {
        let shifted = stops
            .iter()
            .map(|(color, at)| (color.clone(), at - first + start));
        all.extend(shifted);
        start += length;
    }
    within(&all).unwrap_or(stops)
}

/// The part of a gradient from 0 to 1, with the colours it has there. None when
/// they aren't known, because they follow a variable.
fn within(stops: &[(String, f64)]) -> Option<Vec<(String, f64)>> {
    let color_at = |place: f64| {
        let next = stops.partition_point(|(_, at)| *at < place);
        let before = next.checked_sub(1).map(|at| &stops[at]);
        let (Some(before), Some(after)) = (before, stops.get(next)) else {
            // Beyond its ends a gradient goes on in the same colour.
            let own = before.or_else(|| stops.first())?;
            return Some((own.0.clone(), place));
        };
        let read = |own: &str| own.parse::<Color>().ok();
        let share = (place - before.1) / (after.1 - before.1).max(1e-9);
        #[expect(clippy::cast_possible_truncation, reason = "a share")]
        let own = read(&before.0)?.toward(read(&after.0)?, share as f32, Mix::Srgb);
        Some((own.to_string(), place))
    };
    let mut all: Vec<_> = stops
        .iter()
        .filter(|(_, at)| (0.0..=1.0).contains(at))
        .cloned()
        .collect();
    if all.first().is_none_or(|(_, at)| *at > 1e-9) {
        all.insert(0, color_at(0.0)?);
    }
    if all.last().is_none_or(|(_, at)| *at < 1.0 - 1e-9) {
        all.push(color_at(1.0)?);
    }
    Some(all)
}

/// `at 50% 0%`, `at top left`, `at 20px 100%` and the like, as fractions of
/// the box.
fn place(words: &[&str], (w, h): (f64, f64)) -> [f64; 2] {
    let mut at = [0.5, 0.5];
    for (next, word) in words.iter().enumerate() {
        match *word {
            "left" => at[0] = 0.0,
            "right" => at[0] = 1.0,
            "top" => at[1] = 0.0,
            "bottom" => at[1] = 1.0,
            "center" => {}
            other => {
                let side = if next == 0 { w } else { h };
                if let Some(value) = Along::read(other).filter(|_| next < 2) {
                    at[next] = value.of(side);
                }
            }
        }
    }
    at
}

/// The angle that points at a side or corner. Corners take the box's shape
/// into account, so the colours meet along its other diagonal.
fn toward(side: &[&str], (w, h): (f64, f64)) -> f64 {
    let has = |word: &str| side.contains(&word);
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

/// A gradient as it was written before there was a standard, in today's words.
/// Lines were told by where they start, and their angles went the other way
/// round from the right side on. Round ones had their place before their size.
fn modern(text: &str, (w, h): (f64, f64)) -> String {
    let Some((kind, parts)) = text.split_once('(') else {
        return text.to_owned();
    };
    let parts = split(parts.strip_suffix(')').unwrap_or(parts), ',');
    let first = parts
        .first()
        .map(|own| own.to_lowercase())
        .unwrap_or_default();
    let words = split(&first, ' ');
    let is_side = |own: &&str| matches!(*own, "left" | "right" | "top" | "bottom" | "center");
    let (said, rest) = if kind.ends_with("linear-gradient") {
        let toward = |start: &str, end: &str| {
            let has = |own: &str| f64::from(u8::from(words.contains(&own)));
            has(start) - has(end)
        };
        if words.iter().all(is_side) {
            // Those that start in a corner end in the other, along the line
            // between the two.
            let (across, down) = (toward("left", "right") * w, toward("top", "bottom") * h);
            let own = across.atan2(-down).to_degrees();
            (format!("{own}deg"), &parts[1..])
        } else if let Some(own) = angle(&first).filter(|_| words.len() == 1) {
            (format!("{}deg", 90.0 - own), &parts[1..])
        } else {
            return text.to_owned();
        }
    } else if kind.ends_with("radial-gradient") {
        let is_place = |own: &&str| is_side(own) || Along::read(own).is_some();
        let at = usize::from(!words.is_empty() && words.iter().all(is_place));
        let size = parts.get(at).map(|own| own.to_lowercase());
        let size = size.unwrap_or_default();
        let size: Vec<&str> = split(&size, ' ')
            .into_iter()
            .map(|own| match own {
                "contain" => "closest-side",
                "cover" => "farthest-corner",
                own => own,
            })
            .collect();
        let is_size = !size.is_empty() && size.iter().all(|own| shapes(own));
        let place = if at == 1 { &*first } else { "center" };
        let size = if is_size {
            size.join(" ")
        } else {
            String::new()
        };
        (
            format!("{size} at {place}"),
            &parts[at + usize::from(is_size)..],
        )
    } else {
        return text.to_owned();
    };
    format!("{kind}({said}, {})", rest.join(", "))
}

/// Whether something is a colour, or stands for one.
fn is_color(text: &str) -> bool {
    text.starts_with('$') || text.starts_with("var(") || text.parse::<Color>().is_ok()
}

/// Reads a CSS gradient as a paint for a box of this size.
#[must_use]
pub fn gradient(text: &str, size: (f64, f64)) -> Option<Json> {
    let text = text.trim();
    let known = text.strip_prefix("-webkit-");
    let known = known.map(|own| modern(own, size));
    let text = known.as_deref().unwrap_or(text);
    let plain = text.strip_prefix("repeating-");
    let (kind, rest) = plain.unwrap_or(text).split_once("-gradient(")?;
    let parts = split(rest.strip_suffix(')')?, ',');
    let first = parts.first()?.to_lowercase();
    let (mix, words) = told(&first);
    let stops = |whole: f64, is_round: bool| Stops {
        mix,
        whole,
        is_round,
        is_repeating: plain.is_some(),
    };
    let rest = |says: bool| {
        if says || mix.is_some() {
            &parts[1..]
        } else {
            &parts[..]
        }
    };
    match kind {
        "linear" => {
            let turned = match words.as_slice() {
                ["to", side @ ..] => Some(toward(side, size)),
                [own] => {
                    let starts = |own: char| own.is_ascii_digit() || matches!(own, '-' | '.');
                    own.starts_with(starts).then(|| angle(own)).flatten()
                }
                _ => None,
            };
            let (from, to) = gradient_line(turned.unwrap_or(180.0), size);
            let whole = ((to[0] - from[0]) * size.0).hypot((to[1] - from[1]) * size.1);
            let stops = stops(whole, false).read(rest(turned.is_some()))?;
            Some(json!({"paint": "linear", "from": from, "to": to, "stops": stops}))
        }
        "radial" => {
            let before = words.iter().position(|word| *word == "at");
            let at = before.map_or([0.5, 0.5], |from| place(&words[from + 1..], size));
            let shape = &words[..before.unwrap_or(words.len())];
            // The first colour can have a place, which is no size.
            let is_shape = shape.iter().all(|word| shapes(word));
            let shape = if is_shape { shape } else { &[] };
            let (is_shaped, [rx, ry]) = radii(shape, at, size);
            let stops = stops(rx * size.0, false).read(rest(is_shaped || before.is_some()))?;
            Some(json!({"paint": "radial", "at": at, "size": [rx * 2.0, ry * 2.0], "stops": stops}))
        }
        "conic" => {
            let is_told = matches!(words.first(), Some(&("from" | "at")));
            let from = words.iter().position(|word| *word == "from");
            let turned = from.and_then(|at| words.get(at + 1));
            let turned = turned.and_then(|word| angle(word)).unwrap_or(0.0);
            let at = words.iter().position(|word| *word == "at");
            let at = at.map_or([0.5, 0.5], |from| place(&words[from + 1..], size));
            let stops = stops(1.0, true).read(rest(is_told))?;
            Some(json!({"paint": "angular", "at": at, "angle": turned, "stops": stops}))
        }
        _ => None,
    }
}

/// Whether a word is about the shape or size of a round gradient.
fn shapes(word: &str) -> bool {
    matches!(word, "circle" | "ellipse")
        || word.starts_with("closest-")
        || word.starts_with("farthest-")
        || Along::read(word).is_some()
}

/// How far a round gradient reaches to the side and down, as fractions of the
/// box, and whether these words were about that at all.
fn radii(words: &[&str], at: [f64; 2], (w, h): (f64, f64)) -> (bool, [f64; 2]) {
    let has = |word: &str| words.contains(&word);
    let (w, h) = (w.max(1e-6), h.max(1e-6));
    // Sizes can be given outright, as Figma does when it copies CSS.
    let sizes: Vec<Along> = words.iter().filter_map(|word| Along::read(word)).collect();
    if let Some(first) = sizes.first() {
        let rx = first.of(w);
        let ry = match sizes.get(1) {
            Some(second) => second.of(h),
            None if first.share == 0.0 => first.of(h),
            None => first.share,
        };
        return (true, [rx, ry]);
    }
    let is_near = words.iter().any(|word| word.starts_with("closest"));
    let is_corner = !words.iter().any(|word| word.ends_with("-side"));
    let is_told = !is_corner
        || has("circle")
        || has("ellipse")
        || words.iter().any(|word| word.ends_with("-corner"));
    let reach = |at: f64| {
        if is_near {
            at.min(1.0 - at).abs()
        } else {
            at.max(1.0 - at)
        }
    };
    let (rx, ry) = (reach(at[0]), reach(at[1]));
    if has("circle") {
        let radius = match (is_corner, is_near) {
            (true, _) => (rx * w).hypot(ry * h),
            (false, true) => (rx * w).min(ry * h),
            (false, false) => (rx * w).max(ry * h),
        };
        return (is_told, [radius / w, radius / h]);
    }
    let by = if is_corner {
        std::f64::consts::SQRT_2
    } else {
        1.0
    };
    (is_told, [rx * by, ry * by])
}

#[cfg(test)]
#[path = "gradient_tests.rs"]
mod tests;
