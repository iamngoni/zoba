//
//  Zoba
//  fonts.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Font families as web pages know them.

use zoba_fonts::{Kind, known};

use crate::vars::css::quoted;

/// The words style sheets have for whatever font of a kind there is.
const GENERIC: [&str; 9] = [
    "serif",
    "sans-serif",
    "monospace",
    "cursive",
    "fantasy",
    "system-ui",
    "ui-monospace",
    "ui-sans-serif",
    "ui-serif",
];

/// The names in a list of families.
pub(crate) fn names(list: &str) -> impl Iterator<Item = &str> {
    list.split(',')
        .map(|name| name.trim().trim_matches(['"', '\'']))
        .filter(|name| !name.is_empty())
}

/// What to use when a family isn't there.
fn fallback(name: &str) -> &'static str {
    if let Some(family) = known(name) {
        return match family.kind {
            Kind::Sans | Kind::Display => "sans-serif",
            Kind::Serif => "serif",
            Kind::Script => "cursive",
            Kind::Mono => "monospace",
        };
    }
    let name = name.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|word| name.contains(word));
    if has(&["mono", "code", "courier", "menlo", "consolas", "monaco"]) {
        "monospace"
    } else if has(&[
        "serif", "georgia", "times", "garamond", "palatino", "new york",
    ]) && !has(&["sans"])
    {
        "serif"
    } else {
        "sans-serif"
    }
}

/// Font families as a style sheet lists them, with something to fall back on
/// at the end.
pub(crate) fn font_family(list: &str) -> String {
    let is_generic = |name: &str| GENERIC.contains(&name);
    let written = |name: &str| {
        if is_generic(name) {
            name.to_owned()
        } else {
            quoted(name)
        }
    };
    let mut out: Vec<String> = names(list).map(written).collect();
    if !names(list).any(is_generic) {
        let first = names(list).next().unwrap_or_default();
        out.push(fallback(first).to_owned());
    }
    out.join(", ")
}

#[cfg(test)]
#[path = "fonts_tests.rs"]
mod tests;
