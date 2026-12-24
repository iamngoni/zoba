//
//  Zoba
//  svg.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Lets SVGs stand on their own.

use std::borrow::Cow;

use crate::size::{attributes, svg_tag};

/// What a web page adds to an SVG that is written into it.
const NAMES: [(&str, &str); 2] = [
    ("xmlns", "http://www.w3.org/2000/svg"),
    ("xmlns:xlink", "http://www.w3.org/1999/xlink"),
];

/// An SVG with the names it may leave out inside a web page. Without them it
/// isn't a picture as a file of its own.
#[must_use]
pub fn whole_svg(text: &str) -> Cow<'_, str> {
    let is_tag = |tag: &&str| tag.starts_with(|next: char| next.is_whitespace() || next == '>');
    let Some(tag) = svg_tag(text).filter(is_tag) else {
        return Cow::Borrowed(text);
    };
    let is_missing = |(name, _): &&(&str, &str)| {
        let is_used = *name == "xmlns" || tag.contains("xlink:");
        is_used && attributes(tag).all(|(own, _)| own != *name)
    };
    let mut missing = String::new();
    for (name, of) in NAMES.iter().filter(is_missing) {
        missing.extend([" ", name, "=\"", of, "\""]);
    }
    if missing.is_empty() {
        return Cow::Borrowed(text);
    }
    let start = &text[..text.len() - tag.len()];
    Cow::Owned(format!("{start}{missing}{tag}"))
}

#[cfg(test)]
#[path = "svg_tests.rs"]
mod tests;
