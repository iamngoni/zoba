//
//  Zoba
//  svg.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Lets SVGs stand on their own, and tells what they do in boxes of another
//! shape.

use std::{
    borrow::Cow,
    fmt::{self, Write as _},
};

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

/// What an SVG does in a box of another shape than its own. A photo is always
/// pulled into the shape of its box.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Aspect {
    /// So is this one.
    #[default]
    Pulled,
    /// It keeps its shape, and the room that is left stands around it.
    Kept {
        /// Whether it covers the box. If not, all of it is there.
        covers: bool,
        /// The share of the room that is to its left.
        x: f64,
        /// The share of the room that is above it.
        y: f64,
    },
}

/// As `preserveAspectRatio` has it.
impl fmt::Display for Aspect {
    fn fmt(&self, to: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self::Kept { covers, x, y } = *self else {
            return to.write_str("none");
        };
        let word = |share: f64| match share {
            own if own < 0.25 => "Min",
            own if own > 0.75 => "Max",
            _ => "Mid",
        };
        let kind = if covers { "slice" } else { "meet" };
        write!(to, "x{}Y{} {kind}", word(x), word(y))
    }
}

impl Aspect {
    /// What the outermost element of an SVG says. One without a `viewBox` has
    /// nothing that it could keep.
    #[must_use]
    pub fn of(svg: &str) -> Self {
        let mut own = Self::Kept {
            covers: false,
            x: 0.5,
            y: 0.5,
        };
        let mut has_view = false;
        for (name, value) in svg_tag(svg).into_iter().flat_map(attributes) {
            match name {
                "viewBox" => has_view = true,
                "preserveAspectRatio" => own = Self::read(value).unwrap_or(own),
                _ => {}
            }
        }
        if has_view { own } else { Self::Pulled }
    }

    fn read(words: &str) -> Option<Self> {
        let mut words = words.split_whitespace();
        let place = words.next()?;
        if place == "none" {
            return Some(Self::Pulled);
        }
        let share = |own: &str| match own {
            "Min" => Some(0.0),
            "Mid" => Some(0.5),
            "Max" => Some(1.0),
            _ => None,
        };
        let (x, y) = place.strip_prefix('x')?.split_once('Y')?;
        Some(Self::Kept {
            covers: words.next() == Some("slice"),
            x: share(x)?,
            y: share(y)?,
        })
    }

    /// Where something `natural` large is in a box, and how large: from the
    /// left, from the top, across and down.
    #[must_use]
    pub fn place(self, natural: (f64, f64), room: (f64, f64)) -> [f64; 4] {
        let Self::Kept { covers, x, y } = self else {
            return [0.0, 0.0, room.0, room.1];
        };
        let (across, down) = (room.0 / natural.0, room.1 / natural.1);
        let by = if covers {
            across.max(down)
        } else {
            across.min(down)
        };
        let (w, h) = (natural.0 * by, natural.1 * by);
        [(room.0 - w) * x, (room.1 - h) * y, w, h]
    }
}

/// Whether an SVG says how large it is, and not only which shape it has.
#[must_use]
pub fn has_size(svg: &str) -> bool {
    let is_length = |name: &str, value: &str| {
        matches!(name, "width" | "height") && !value.trim_end().ends_with('%')
    };
    let mut all = svg_tag(svg).into_iter().flat_map(attributes);
    all.any(|(name, value)| is_length(name, value))
}

/// The same SVG in a box of another size, as a browser draws it there. It is
/// `natural` large by itself.
#[must_use]
pub fn sized_svg(svg: &str, natural: (f64, f64), (w, h): (f64, f64)) -> Option<String> {
    let tag = svg_tag(svg)?;
    let mut kept = String::new();
    let mut has_view = false;
    let mut end = 0;
    for (name, value) in attributes(tag) {
        has_view |= name == "viewBox";
        // Where this one ends, with the quote after it.
        end = value.as_ptr().addr() - tag.as_ptr().addr() + value.len() + 1;
        if !matches!(name, "width" | "height" | "x" | "y") {
            let quote = &tag[end - 1..end];
            kept.extend([" ", name, "=", quote, value, quote]);
        }
    }
    if !has_view {
        let (w, h) = natural;
        let _ = write!(
            kept,
            " viewBox=\"0 0 {w} {h}\" preserveAspectRatio=\"none\""
        );
    }
    let rest = &tag[end..];
    Some(format!("<svg width=\"{w}\" height=\"{h}\"{kept}{rest}"))
}

#[cfg(test)]
#[path = "svg_tests.rs"]
mod tests;
