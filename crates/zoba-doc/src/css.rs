//
//  Zoba
//  css.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Reads the bits of CSS that agents and people write from habit, such as
//! `linear-gradient(135deg, #2F9E80, #17231F)` and `0 4px 16px #0002`, and what
//! browsers say about the look of elements.

mod gradient;

use serde_json::{Value as Json, json};

pub use gradient::{Along, gradient, gradient_line, stretched_line};

pub(crate) use gradient::spread;

/// Splits at `separator`, but not inside brackets.
#[must_use]
pub fn split(text: &str, separator: char) -> Vec<&str> {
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
#[must_use]
pub fn length(text: &str, em: f64) -> Option<f64> {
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
#[must_use]
pub fn fraction(text: &str) -> Option<f64> {
    match text.trim().strip_suffix('%') {
        Some(percent) => number(percent).map(|percent| percent / 100.0),
        None => number(text),
    }
}

/// An angle in degrees.
#[must_use]
pub fn angle(text: &str) -> Option<f64> {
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

/// Reads `0 4px 16px 0 rgba(0,0,0,.1), inset 0 1px #fff` as effects, with the
/// one CSS puts on top last.
#[must_use]
pub fn shadows(text: &str) -> Option<Vec<Json>> {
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
#[must_use]
pub fn border(text: &str) -> Option<Json> {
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
#[must_use]
pub fn blur(text: &str) -> Option<f64> {
    length(text.trim().strip_prefix("blur(")?.strip_suffix(')')?, 16.0)
}

/// The columns in `repeat(3, 1fr)` or `200px 1fr`.
#[must_use]
pub fn columns(text: &str) -> Option<Json> {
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
