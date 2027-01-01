//
//  Zoba
//  style.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What an element looks like, as declarations of a style sheet.

/// Every property that is used, in the order they are written in: where
/// something is, how it lays out what is in it, how big it is, and then what
/// it looks like.
const ORDER: &[&str] = &[
    "content",
    "isolation",
    "position",
    "z-index",
    "inset",
    "top",
    "right",
    "bottom",
    "left",
    "display",
    "flex-direction",
    "flex-wrap",
    "grid-template-columns",
    "grid-template-rows",
    "align-content",
    "justify-content",
    "justify-items",
    "align-items",
    "gap",
    "flex",
    "flex-shrink",
    "grid-column",
    "grid-row",
    "justify-self",
    "align-self",
    "width",
    "min-width",
    "max-width",
    "height",
    "min-height",
    "max-height",
    "margin",
    "padding",
    "overflow",
    "object-fit",
    "font-family",
    "font-size",
    "font-weight",
    "font-style",
    "font-variant-numeric",
    "font-feature-settings",
    "font-variation-settings",
    "-webkit-font-smoothing",
    "line-height",
    "letter-spacing",
    "vertical-align",
    "text-align",
    "text-decoration-line",
    "text-overflow",
    "white-space",
    "overflow-wrap",
    "-webkit-box-orient",
    "-webkit-line-clamp",
    "color",
    "background",
    "background-clip",
    "background-blend-mode",
    "border",
    "border-top",
    "border-right",
    "border-bottom",
    "border-left",
    "border-width",
    "border-radius",
    "outline",
    "outline-offset",
    "box-shadow",
    "text-shadow",
    "-webkit-text-stroke",
    "paint-order",
    "visibility",
    "opacity",
    "mix-blend-mode",
    "filter",
    "backdrop-filter",
    "translate",
    "rotate",
    "scale",
    "transform-origin",
    "clip-path",
    "mask",
    "pointer-events",
];

fn place_of(property: &str) -> usize {
    let place = ORDER.iter().position(|known| *known == property);
    debug_assert!(place.is_some(), "{property} isn't in the list");
    place.unwrap_or(ORDER.len())
}

/// Declarations, always in the same order, whatever order they came in.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) struct Style(Vec<(&'static str, String)>);

impl Style {
    /// Says what a property is, whatever it was before.
    pub fn put(&mut self, property: &'static str, value: impl Into<String>) {
        let place = place_of(property);
        let at = self.0.partition_point(|(own, _)| place_of(own) < place);
        match self.0.get_mut(at) {
            Some((own, old)) if *own == property => *old = value.into(),
            _ => self.0.insert(at, (property, value.into())),
        }
    }

    pub fn with(mut self, property: &'static str, value: impl Into<String>) -> Self {
        self.put(property, value);
        self
    }

    pub fn get(&self, property: &str) -> Option<&str> {
        let own = self.0.iter().find(|(own, _)| *own == property);
        own.map(|(_, value)| &**value)
    }

    pub fn has(&self, property: &str) -> bool {
        self.get(property).is_some()
    }

    /// Takes a declaration out.
    pub fn take(&mut self, property: &str) -> Option<String> {
        let at = self.0.iter().position(|(own, _)| *own == property)?;
        Some(self.0.remove(at).1)
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = (&'static str, &str)> {
        self.0.iter().map(|(property, value)| (*property, &**value))
    }
}

/// A number with as many digits as anybody could see.
pub(crate) fn number(value: f64) -> String {
    // Adding nothing turns -0 into 0.
    let value = (value * 1000.0).round() / 1000.0 + 0.0;
    value.to_string()
}

/// A length.
pub(crate) fn px(value: f64) -> String {
    match number(value) {
        zero if zero == "0" => zero,
        number => number + "px",
    }
}

/// A part of something, from 0 to 1.
pub(crate) fn percent(value: f64) -> String {
    match number(value * 100.0) {
        zero if zero == "0" => zero,
        number => number + "%",
    }
}

/// Four sides or corners, as short as they can be: those that say the same as
/// the one across from them are left out.
pub(crate) fn sides([top, right, bottom, left]: [String; 4]) -> String {
    if left != right {
        format!("{top} {right} {bottom} {left}")
    } else if top != bottom {
        format!("{top} {right} {bottom}")
    } else if top != right {
        format!("{top} {right}")
    } else {
        top
    }
}

/// The lengths of a value, taken apart at the spaces that aren't inside
/// brackets or quotes.
pub(crate) fn parts(value: &str) -> Vec<&str> {
    split(value, ' ')
}

/// A list, taken apart at its own commas.
pub(crate) fn list(value: &str) -> Vec<&str> {
    let all = split(value, ',').into_iter();
    all.map(str::trim).collect()
}

fn split(value: &str, by: char) -> Vec<&str> {
    let (mut depth, mut quote) = (0_usize, None);
    let mut all = Vec::new();
    let mut start = 0;
    for (at, letter) in value.char_indices() {
        match (quote, letter) {
            (Some(open), _) if letter == open => quote = None,
            (None, '"' | '\'') => quote = Some(letter),
            (None, '(') => depth += 1,
            (None, ')') => depth = depth.saturating_sub(1),
            (None, _) if letter == by && depth == 0 => {
                all.push(&value[start..at]);
                start = at + letter.len_utf8();
            }
            _ => {}
        }
    }
    all.push(&value[start..]);
    all.retain(|part| !part.trim().is_empty());
    all
}

#[cfg(test)]
#[path = "style_tests.rs"]
mod tests;
