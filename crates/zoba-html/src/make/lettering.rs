//
//  Zoba
//  lettering.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! How letters look: their font, size and colour, and what styles do to some
//! of them alone.

use serde_json::{Value as Json, json};
use zoba_doc::css;
use zoba_file::JsonMap;

use super::{
    Lens, Maker,
    heavy::cut_of,
    lines::Letters,
    spread::{sizes, voice},
};
use crate::{piece::number, style::Style};

/// How large small capitals are that a browser makes itself, as a share of the
/// others.
const SMALL: f64 = 0.7;

/// Which letters are small capitals.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Capitals {
    None,
    /// The small letters.
    Small,
    /// All of them.
    All,
}

pub(super) fn capitals(style: &Style) -> Capitals {
    match style.get("font-variant-caps") {
        "small-caps" => Capitals::Small,
        "all-small-caps" => Capitals::All,
        _ => Capitals::None,
    }
}

/// Parts of a text for which something is the same.
fn split(text: &str, is: impl Fn(char) -> bool) -> Vec<(&str, bool)> {
    let mut parts = Vec::new();
    let (mut start, mut before) = (0, None);
    for (at, letter) in text.char_indices() {
        let own = is(letter);
        if let Some(before) = before.filter(|before| *before != own) {
            parts.push((&text[start..at], before));
            start = at;
        }
        before = Some(own);
    }
    parts.extend(before.map(|before| (&text[start..], before)));
    parts
}

impl Maker<'_> {
    /// How some letters look, as the keys of a run, and whether Zoba has their
    /// font.
    pub(super) fn letters(&mut self, own: &Letters<'_>, pitch: f64, lens: Lens) -> (JsonMap, bool) {
        let (mut keys, is_there) = self.lettering(&own.text.style, pitch, lens);
        if own.opacity < 0.999
            && let Some(color) = keys.get("fill").and_then(Json::as_str)
            && let Ok(color) = color.parse::<zoba_file::Color>()
        {
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "a share of a byte"
            )]
            let alpha = (f64::from(color.a) * own.opacity).round() as u8;
            let faded = color.with_alpha(alpha).to_string();
            keys.insert("fill".to_owned(), json!(faded));
        }
        if let Some(link) = own.link.filter(|own| own.starts_with("http")) {
            keys.insert("link".to_owned(), json!(link));
        }
        (keys, is_there)
    }

    /// How letters in some style look.
    pub(super) fn lettering(&mut self, style: &Style, pitch: f64, lens: Lens) -> (JsonMap, bool) {
        let mut keys = JsonMap::new();
        let (family, optical) = self.family(style);
        let size = style.number("font-size");
        let mut weight = family.weight.unwrap_or_else(|| style.number("font-weight"));
        let mut axes = JsonMap::new();
        if let Some(optical) = optical {
            axes.insert("opsz".to_owned(), number(optical));
        }
        for own in css::split(style.get("font-variation-settings"), ',') {
            let mut parts = css::split(own, ' ').into_iter();
            let axis = parts.next().map(|own| own.trim_matches(['"', '\'']));
            let value = parts.next().and_then(|own| own.parse::<f64>().ok());
            match (axis, value) {
                // This one wins over the weight that styles ask for.
                (Some("wght"), Some(value)) => weight = value,
                (Some(axis), Some(value)) if axis.len() == 4 => {
                    axes.insert(axis.to_owned(), number(value));
                }
                _ => {}
            }
        }
        if family.missing.is_some() {
            weight = self.heavy.get(&cut_of(style)).copied().unwrap_or(weight);
        }
        let mut set = |key: &str, value: Json| drop(keys.insert(key.to_owned(), value));
        set("font", json!(family.name));
        set("size", number(size * lens.scale));
        if (weight - 400.0).abs() > 0.5 && weight > 0.0 {
            set("weight", number(weight));
        }
        if !matches!(style.get("font-style"), "normal" | "") {
            set("italic", json!(true));
        }
        if size > 0.0 {
            let lines = (pitch / size * 1e4).round() / 1e4;
            set("lineHeight", json!(lines));
        }
        let spread = self.spread.get(&voice(style)).copied().unwrap_or(0.0);
        let tracking = (style.number("letter-spacing") + spread) * lens.scale;
        if tracking.abs() > 0.004 {
            set("tracking", json!((tracking * 1e3).round() / 1e3));
        }
        let line = style.get("text-decoration-line");
        for (word, key) in [("underline", "underline"), ("line-through", "strike")] {
            if line.contains(word) {
                set(key, json!(true));
            }
        }
        let case = match style.get("text-transform") {
            "uppercase" => Some("upper"),
            "lowercase" => Some("lower"),
            "capitalize" => Some("title"),
            _ => None,
        };
        if let Some(case) = case {
            set("case", json!(case));
        }
        let features = features(style);
        if !features.is_empty() {
            set("features", json!(features));
        }
        if !axes.is_empty() {
            set("axes", json!(axes));
        }
        let color = style.color("-webkit-text-fill-color");
        let color = color.or_else(|| style.color("color")).unwrap_or_default();
        set("fill", json!(color.to_string()));
        (keys, family.missing.is_none())
    }

    /// The parts of some words that look different from each other although they
    /// have the same styles: spaces that are wider than usual, and capitals that
    /// are smaller.
    pub(super) fn varied<'t>(
        &mut self,
        words: &'t str,
        keys: JsonMap,
        style: &Style,
        lens: Lens,
    ) -> Vec<(&'t str, JsonMap)> {
        let more = style.number("word-spacing") * lens.scale;
        let small = capitals(style);
        let is_made = small != Capitals::None && !self.has_capitals(style);
        if more.abs() < 0.05 && !is_made {
            return vec![(words, keys)];
        }
        let mut plain = keys;
        if is_made {
            let own = plain.get("features").and_then(Json::as_array).cloned();
            let own = own.unwrap_or_default().into_iter();
            let own = own.filter(|own| !matches!(own.as_str(), Some("smcp" | "c2sc")));
            let own: Vec<Json> = own.collect();
            if own.is_empty() {
                plain.shift_remove("features");
            } else {
                plain.insert("features".to_owned(), json!(own));
            }
        }
        let mut wide = plain.clone();
        let tracking = plain.get("tracking").and_then(Json::as_f64);
        let tracking = tracking.unwrap_or(0.0) + more;
        wide.insert("tracking".to_owned(), number(tracking));
        let mut less = plain.clone();
        let size = plain.get("size").and_then(Json::as_f64).unwrap_or(0.0);
        less.insert("size".to_owned(), number(size * SMALL));
        less.insert("case".to_owned(), json!("upper"));
        let is_gap = |own: char| more.abs() >= 0.05 && matches!(own, ' ' | '\u{A0}');
        let is_small = |own: char| match small {
            Capitals::None => false,
            Capitals::Small => own.is_lowercase(),
            Capitals::All => !own.is_whitespace(),
        };
        let mut parts = Vec::new();
        for (part, is_gap) in split(words, is_gap) {
            if is_gap {
                parts.push((part, wide.clone()));
                continue;
            }
            for (part, is_small) in split(part, |own| is_made && is_small(own)) {
                let keys = if is_small { &less } else { &plain };
                parts.push((part, keys.clone()));
            }
        }
        parts
    }

    /// Whether the font of some letters has small capitals of its own.
    fn has_capitals(&mut self, style: &Style) -> bool {
        let cut = cut_of(style);
        if let Some(known) = self.capitals.get(&cut) {
            return *known;
        }
        let (keys, _) = self.lettering(style, style.number("font-size"), Lens::PLAIN);
        let mut plain = keys.clone();
        plain.shift_remove("features");
        let words = "aeghnorstuz";
        let own = sizes(&[(keys, words), (plain, words)], self.studio);
        let has = own.is_some_and(|own| (own[0] - own[1]).abs() > own[1] * 0.002);
        self.capitals.insert(cut, has);
        has
    }
}

/// The OpenType features that styles ask for, as Zoba writes them.
fn features(style: &Style) -> Vec<String> {
    let mut features = Vec::new();
    for word in style.get("font-variant-numeric").split(' ') {
        let own = match word {
            "tabular-nums" => "tnum",
            "proportional-nums" => "pnum",
            "lining-nums" => "lnum",
            "oldstyle-nums" => "onum",
            "slashed-zero" => "zero",
            "ordinal" => "ordn",
            "diagonal-fractions" => "frac",
            "stacked-fractions" => "afrc",
            _ => continue,
        };
        features.push(own.to_owned());
    }
    match style.get("font-variant-caps") {
        "small-caps" => features.push("smcp".to_owned()),
        "all-small-caps" => features.extend(["c2sc", "smcp"].map(ToOwned::to_owned)),
        _ => {}
    }
    for own in css::split(style.get("font-feature-settings"), ',') {
        let mut parts = css::split(own, ' ').into_iter();
        let name = parts.next().map(|own| own.trim_matches(['"', '\'']));
        let Some(name) = name.filter(|own| own.len() == 4) else {
            continue;
        };
        let own = match parts.next() {
            None | Some("1" | "on") => name.to_owned(),
            Some("off") => format!("{name}=0"),
            Some(value) => format!("{name}={value}"),
        };
        if !features.contains(&own) {
            features.push(own);
        }
    }
    features
}

#[cfg(test)]
#[path = "lettering_tests.rs"]
mod tests;
