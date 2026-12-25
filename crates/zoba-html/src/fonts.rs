//
//  Zoba
//  fonts.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Which of the fonts Zoba has a page's letters are in.
//!
//! Pages name lists of families, and builds give fonts names such as
//! `__Inter_d65c78`. So the browser is asked which one it really used, and
//! which instance of one that varies.

use serde_json::Value as Json;
use zoba_draw::has_font;
use zoba_fonts::known;

/// The font a text is really in.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Face {
    /// What the family is called in its file.
    pub family: String,
    /// Whether the page brought it along.
    pub is_own: bool,
    /// How heavy it is, if its name says so. One that varies is called after
    /// the weight it is used in, whatever its family is called.
    pub weight: Option<f64>,
    /// Where it stands on its axes, if it varies.
    pub axes: Vec<(String, f64)>,
}

/// The family a text gets in a design.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Family {
    pub name: String,
    /// How heavy its letters are, where only the name of the file says so.
    pub weight: Option<f64>,
    /// The family the page has, when Zoba hasn't, and this one stands in.
    pub missing: Option<String>,
}

impl Face {
    /// The one that most of a text is in, as the browser tells it.
    pub fn of(fonts: &Json) -> Option<Self> {
        let count = |own: &Json| own["glyphCount"].as_f64().unwrap_or(0.0);
        let own = fonts.as_array()?.iter();
        let own = own.max_by(|a, b| count(a).total_cmp(&count(b)))?;
        let script = own["postScriptName"].as_str().unwrap_or_default();
        Some(Self {
            family: own["familyName"].as_str()?.to_owned(),
            is_own: own["isCustomFont"] == true,
            weight: weight(script.split('_').next().unwrap_or_default()),
            axes: axes(script),
        })
    }

    /// How large the letters are drawn to be read at, for fonts that care.
    pub fn optical_size(&self) -> Option<f64> {
        let own = self.axes.iter().find(|(axis, _)| axis == "opsz");
        own.map(|(_, size)| *size)
    }
}

/// The places on its axes that the name of an instance tells, such as
/// `Inter-Regular_opsz100000_wght2BC0000`: numbers with 16 bits behind the
/// point.
fn axes(name: &str) -> Vec<(String, f64)> {
    let parts = name.split('_').skip(1);
    parts
        .filter_map(|part| {
            let (axis, value) = part.split_at_checked(4)?;
            if value.is_empty() {
                return None;
            }
            let bits = i64::from_str_radix(value, 16).ok()?;
            // Below zero they are written as if they were large.
            let bits = if bits > i64::from(i32::MAX) {
                bits - (1 << 32)
            } else {
                bits
            };
            #[expect(clippy::cast_precision_loss, reason = "32 bits")]
            Some((axis.to_owned(), bits as f64 / 65_536.0))
        })
        .collect()
}

/// What a family is called without what tools add to its name.
fn plain(name: &str) -> String {
    let name = name.trim().trim_matches(['"', '\'']);
    // Next.js: `__Inter_Tight_d65c78`, or `__Inter_Tight_Fallback_d65c78`.
    let name = if let Some(own) = name.strip_prefix("__") {
        let own = own.rsplit_once('_').map_or(own, |(own, _)| own);
        own.trim_end_matches("_Fallback").replace('_', " ")
    } else {
        name.to_owned()
    };
    let mut name = name.as_str();
    loop {
        let ends = [
            " Variable",
            " VF",
            " Var",
            " var",
            "Variable",
            "VF",
            " Webfont",
            " Web",
            " Fallback",
            "-Regular",
            " Regular",
        ];
        let Some(own) = ends.iter().find_map(|end| name.strip_suffix(end)) else {
            break;
        };
        name = own.trim_end_matches(['-', '_', ' ']);
    }
    name.to_owned()
}

/// The family Zoba has by one of these names, however it is written.
fn found(name: &str) -> Option<String> {
    let own = plain(name);
    if own.is_empty() {
        return None;
    }
    let spaced = spaced(&own);
    [own.as_str(), spaced.as_str()]
        .into_iter()
        .find_map(|own| known(own).map(|own| own.name.to_string()))
}

/// What tools call the weights of a family that has a file for each.
const WEIGHTS: [(&str, f64); 21] = [
    ("Hairline", 100.0),
    ("Thin", 100.0),
    ("ExtraLight", 200.0),
    ("Extra Light", 200.0),
    ("UltraLight", 200.0),
    ("ExtLt", 200.0),
    ("Light", 300.0),
    ("Book", 400.0),
    ("Text", 450.0),
    ("Medium", 500.0),
    ("Medm", 500.0),
    ("SemiBold", 600.0),
    ("Semi Bold", 600.0),
    ("SmBld", 600.0),
    ("DemiBold", 600.0),
    ("ExtraBold", 800.0),
    ("Extra Bold", 800.0),
    ("ExtBd", 800.0),
    ("Bold", 700.0),
    ("Heavy", 800.0),
    ("Black", 900.0),
];

/// How heavy the letters of a font called `Inter-SemiBoldItalic` are.
fn weight(name: &str) -> Option<f64> {
    let own = name
        .trim_end_matches("Italic")
        .trim_end_matches("Oblique")
        .trim_end_matches(['-', ' ']);
    if own.ends_with("Regular") {
        return Some(400.0);
    }
    let mut all = WEIGHTS.iter();
    all.find(|(word, _)| own.ends_with(word))
        .map(|(_, weight)| *weight)
}

/// The family and the weight behind a name such as `IBM Plex Mono Medm`.
fn weighed(name: &str) -> Option<(String, f64)> {
    WEIGHTS.iter().find_map(|(word, weight)| {
        let own = name.strip_suffix(word)?.trim_end_matches(['-', ' ']);
        Some((found(own)?, *weight))
    })
}

/// `GeistMono` with a space where its words meet.
fn spaced(name: &str) -> String {
    let mut spaced = String::with_capacity(name.len() + 4);
    let mut before = ' ';
    for letter in name.chars() {
        if letter.is_uppercase() && before.is_lowercase() {
            spaced.push(' ');
        }
        spaced.push(letter);
        before = letter;
    }
    spaced
}

/// The next best that is there, as a browser goes on in a list, or one of the
/// same kind.
fn instead(missing: &str, list: &str) -> String {
    let others = list
        .split(',')
        .map(|own| own.trim().trim_matches(['"', '\'']));
    let next = others.filter(|own| !own.is_empty()).find_map(|own| {
        // Next.js makes one up that is only as wide as the real one.
        let is_made_up = own.contains("Fallback");
        let there = found(own).filter(|_| !is_made_up);
        there.or_else(|| has_font(own).then(|| own.to_owned()))
    });
    next.unwrap_or_else(|| {
        let name = missing.to_lowercase();
        let is = |words: &[&str]| words.iter().any(|own| name.contains(own));
        let own = if is(&["mono", "code", "console"]) {
            "ui-monospace"
        } else if is(&["serif", "roman", "times"]) && !is(&["sans"]) {
            "ui-serif"
        } else {
            "system-ui"
        };
        own.to_owned()
    })
}

/// The family for text in some face, that the page asks for with a list.
pub(crate) fn family(face: Option<&Face>, list: &str) -> Family {
    let there = |name: &str| Family {
        name: name.to_owned(),
        ..Family::default()
    };
    let own = face.map_or("", |face| face.family.as_str());
    // The Mac hides its own fonts behind names with a point.
    if let Some(hidden) = own.strip_prefix('.') {
        let hidden = hidden.to_lowercase();
        let name = match hidden.as_str() {
            own if own.contains("mono") => "ui-monospace",
            own if own.contains("round") => "ui-rounded",
            own if own.contains("new york") || own.contains("serif") => "ui-serif",
            _ => "system-ui",
        };
        return there(name);
    }
    let is_own = face.is_some_and(|face| face.is_own);
    if !is_own && !own.is_empty() && has_font(own) {
        return there(own);
    }
    if let Some(own) = found(own) {
        return there(&own);
    }
    if let Some((name, weight)) = weighed(own) {
        // Files that hold all weights are often called after their lightest.
        let varies = face.is_some_and(|face| {
            let is_other = face.weight.is_some_and(|own| (own - weight).abs() > 1.0);
            is_other || face.axes.iter().any(|(axis, _)| axis == "wght")
        });
        return Family {
            weight: (!varies).then_some(weight),
            ..there(&name)
        };
    }
    // Some rename the family in the file, but not in their styles.
    let mut asked = list.splitn(2, ',');
    let (first, others) = (asked.next().unwrap_or_default(), asked.next());
    if let Some(own) = found(first) {
        return there(&own);
    }
    let names = [own, first].into_iter().map(plain);
    let Some(name) = names.into_iter().find(|own| !own.is_empty()) else {
        return there("system-ui");
    };
    if has_font(&name) {
        return there(&name);
    }
    // Styles know it by a better name than many files do.
    let told = plain(first);
    let is_told = is_own && !told.is_empty();
    Family {
        missing: Some(if is_told { told } else { name.clone() }),
        ..there(&instead(&name, others.unwrap_or_default()))
    }
}

#[cfg(test)]
#[path = "fonts_tests.rs"]
mod tests;
