//
//  Zoba
//  style.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! How the browser says something looks: its computed styles.

use std::sync::Arc;

use zoba_doc::css;
use zoba_file::Color;

/// The styles that are asked for, in order.
pub(crate) const NAMES: [&str; 114] = [
    "-webkit-line-clamp",
    "-webkit-text-fill-color",
    "-webkit-text-stroke-color",
    "-webkit-text-stroke-width",
    "align-content",
    "align-items",
    "align-self",
    "appearance",
    "backdrop-filter",
    "background-blend-mode",
    "background-clip",
    "background-color",
    "background-image",
    "background-origin",
    "background-position",
    "background-repeat",
    "background-size",
    "border-bottom-color",
    "border-bottom-left-radius",
    "border-bottom-right-radius",
    "border-bottom-style",
    "border-bottom-width",
    "border-image-outset",
    "border-image-source",
    "border-left-color",
    "border-left-style",
    "border-left-width",
    "border-right-color",
    "border-right-style",
    "border-right-width",
    "border-top-color",
    "border-top-left-radius",
    "border-top-right-radius",
    "border-top-style",
    "border-top-width",
    "box-decoration-break",
    "box-shadow",
    "clip-path",
    "color",
    "column-count",
    "column-gap",
    "column-span",
    "column-width",
    "content",
    "direction",
    "display",
    "filter",
    "flex-direction",
    "flex-grow",
    "flex-wrap",
    "float",
    "font-family",
    "font-feature-settings",
    "font-size",
    "font-style",
    "font-variant-caps",
    "font-variant-numeric",
    "font-variation-settings",
    "font-weight",
    "grid-auto-flow",
    "grid-column-end",
    "grid-column-start",
    "grid-row-end",
    "grid-row-start",
    "grid-template-columns",
    "justify-content",
    "justify-items",
    "justify-self",
    "letter-spacing",
    "line-height",
    "list-style-image",
    "list-style-position",
    "list-style-type",
    "margin-bottom",
    "margin-left",
    "margin-right",
    "margin-top",
    "mask-clip",
    "mask-composite",
    "mask-image",
    "mask-origin",
    "mask-position",
    "mask-repeat",
    "mask-size",
    "mix-blend-mode",
    "object-fit",
    "object-position",
    "opacity",
    "outline-color",
    "outline-offset",
    "outline-style",
    "outline-width",
    "overflow-x",
    "overflow-y",
    "padding-bottom",
    "padding-left",
    "padding-right",
    "padding-top",
    "position",
    "row-gap",
    "text-align",
    "text-decoration-color",
    "text-decoration-line",
    "text-indent",
    "text-overflow",
    "text-shadow",
    "text-transform",
    "text-wrap-mode",
    "vertical-align",
    "visibility",
    "white-space-collapse",
    "word-spacing",
    "writing-mode",
    "z-index",
];

/// The four sides of a box in the order CSS has them.
pub(crate) const SIDES: [&str; 4] = ["top", "right", "bottom", "left"];

/// The computed styles of something.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Style(Arc<[Arc<str>]>);

impl Style {
    /// Styles with values in the order of [`NAMES`].
    pub fn new(values: impl IntoIterator<Item = Arc<str>>) -> Self {
        Self(values.into_iter().collect())
    }

    /// The value of one of them, or nothing when it wasn't asked for.
    pub fn get(&self, name: &str) -> &str {
        let at = NAMES.binary_search(&name).ok();
        debug_assert!(at.is_some(), "`{name}` isn't asked for");
        at.and_then(|at| self.0.get(at)).map_or("", |own| &**own)
    }

    pub fn is(&self, name: &str, value: &str) -> bool {
        self.get(name) == value
    }

    /// A length or another number. Zero for words such as `normal`.
    pub fn number(&self, name: &str) -> f64 {
        css::length(self.get(name), 16.0).unwrap_or(0.0)
    }

    pub fn color(&self, name: &str) -> Option<Color> {
        self.get(name).parse().ok()
    }

    /// How wide the border on each side is.
    pub fn borders(&self) -> [f64; 4] {
        SIDES.map(|side| {
            let is_there = !matches!(self.get(&format!("border-{side}-style")), "none" | "hidden");
            let width = self.number(&format!("border-{side}-width"));
            if is_there { width } else { 0.0 }
        })
    }

    /// The room between the border and what is inside, on each side.
    pub fn padding(&self) -> [f64; 4] {
        SIDES.map(|side| self.number(&format!("padding-{side}")))
    }

    /// The same for a box that is open on the `left` or `right`, where it goes
    /// on in another line.
    pub fn without(&self, side: &str) -> Self {
        let mut own: Vec<Arc<str>> = self.0.to_vec();
        let none: Arc<str> = Arc::from("0px");
        for name in [
            format!("border-{side}-width"),
            format!("padding-{side}"),
            format!("margin-{side}"),
            format!("border-top-{side}-radius"),
            format!("border-bottom-{side}-radius"),
        ] {
            let at = NAMES.binary_search(&name.as_str()).ok();
            if let Some(own) = at.and_then(|at| own.get_mut(at)) {
                *own = Arc::clone(&none);
            }
        }
        Self(own.into())
    }

    /// Whether something with these can be seen, as far as it says itself.
    pub fn is_seen(&self) -> bool {
        self.is("visibility", "visible")
    }

    /// Whether it stands in a line of text, as letters do.
    pub fn is_inline(&self) -> bool {
        self.get("display").starts_with("inline") || self.is("display", "ruby")
    }

    /// Whether its place is given, whatever stands around it.
    pub fn is_free(&self) -> bool {
        matches!(self.get("position"), "absolute" | "fixed")
    }

    /// Whether it hides what sticks out of it.
    pub fn clips(&self) -> bool {
        !self.is("overflow-x", "visible") || !self.is("overflow-y", "visible")
    }
}

#[cfg(test)]
#[path = "style_tests.rs"]
mod tests;
