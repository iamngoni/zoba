//
//  Zoba
//  names.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What the names of layers say about the page: which of them are buttons and
//! headings, and what their classes are called.

use zoba_file::Kind;

use crate::names::Case;

/// The longest class, in words.
const WORDS: usize = 4;

/// The last words of the first part of a name: `Button` of `Button/Primary`,
/// and `button` of `Save button`.
fn is_a(name: &str, all: &[&str]) -> bool {
    let first = name.split(['/', ',']).next().unwrap_or_default();
    let first = format!("-{}", Case::Kebab.of(first));
    all.iter().any(|word| first.ends_with(&format!("-{word}")))
}

/// The element that suits a layer with a name, when there is one that says
/// more than `div`.
pub(crate) fn tag_for(name: &str) -> Option<&'static str> {
    let known: [(&[&str], &'static str); 6] = [
        (&["button", "btn", "cta"], "button"),
        (&["nav", "navbar", "navigation", "tab-bar", "tabbar"], "nav"),
        (&["header", "app-bar", "top-bar"], "header"),
        (&["footer"], "footer"),
        (&["sidebar", "side-bar", "aside"], "aside"),
        (&["section", "hero"], "section"),
    ];
    let mut known = known.into_iter();
    known
        .find(|(words, _)| is_a(name, words))
        .map(|(_, tag)| tag)
}

/// The heading that suits text with a name.
pub(crate) fn heading_for(name: &str) -> Option<&'static str> {
    let kebab = Case::Kebab.of(name);
    let level = |at: usize| ["h1", "h2", "h3", "h4", "h5", "h6"][at];
    for (at, number) in ('1'..='6').enumerate() {
        if kebab == format!("h{number}") || kebab == format!("heading-{number}") {
            return Some(level(at));
        }
    }
    if is_a(name, &["page-title", "screen-title", "headline"]) {
        return Some("h1");
    }
    is_a(name, &["heading", "section-title"]).then_some("h2")
}

/// What a button without any words is called, for people who can't see it:
/// what its name says apart from being one, or else what its icon is.
pub(crate) fn label_for(name: &str, icon: Option<&str>) -> Option<String> {
    let first = name.split(['/', ',']).next().unwrap_or_default();
    let first = Case::Kebab.of(first);
    let words = first
        .split('-')
        .filter(|word| !["", "button", "btn", "cta", "icon"].contains(word));
    let own = words.collect::<Vec<_>>().join(" ");
    let own = if own.is_empty() {
        icon?.replace('-', " ")
    } else {
        own
    };
    let mut letters = own.chars();
    let start = letters.next()?.to_uppercase();
    Some(start.chain(letters).collect())
}

/// The name somebody gave a layer. Without one it is called what it is.
pub(crate) fn own_name(name: &str) -> Option<&str> {
    let is_kind = !matches!(Kind::from_name(name), Kind::Other(_));
    (!is_kind && !name.trim().is_empty()).then_some(name)
}

/// The class for a layer with a name. A style sheet can't have one that
/// starts with a digit.
pub(crate) fn class_for(name: &str) -> String {
    let kebab = Case::Kebab.of(name);
    let words: Vec<&str> = kebab.split('-').take(WORDS).collect();
    let short = words.join("-");
    if short.is_empty() {
        "layer".to_owned()
    } else if short.starts_with(|first: char| first.is_ascii_digit()) {
        format!("layer-{short}")
    } else {
        short
    }
}

#[cfg(test)]
#[path = "names_tests.rs"]
mod tests;
