//
//  Zoba
//  element.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! The parts of a page, and how they are written.

use std::fmt::Write as _;

use super::style::Style;

/// A part of a page.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Element {
    pub tag: &'static str,
    /// What the layer is called, which its class is named after.
    pub name: String,
    pub style: Style,
    /// Something drawn over all of it, which style sheets add by themselves.
    pub sheets: Vec<Sheet>,
    /// Whether it holds words, between which a space can be seen.
    pub is_line: bool,
    /// Its classes, once it has some.
    pub class: String,
    pub attributes: Vec<(String, String)>,
    pub inside: Vec<Inside>,
}

/// Something a style sheet adds to an element.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Sheet {
    pub place: Place,
    pub style: Style,
}

/// Whether it comes before what is in the element, or after it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Place {
    Before,
    After,
}

impl Place {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Before => "before",
            Self::After => "after",
        }
    }
}

/// Something in an element.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Inside {
    Element(Element),
    Words(String),
    /// A new line in the middle of words.
    Break,
    /// A drawing, which is written as it is.
    Drawing(String),
}

impl Element {
    pub fn new(tag: &'static str, name: impl Into<String>) -> Self {
        Self {
            tag,
            name: name.into(),
            ..Self::default()
        }
    }

    pub fn put(&mut self, attribute: impl Into<String>, value: impl Into<String>) {
        self.attributes.push((attribute.into(), value.into()));
    }

    /// Visits it and every element in it, parents first.
    pub fn walk<'a>(&'a self, visit: &mut impl FnMut(&'a Self)) {
        visit(self);
        for inside in &self.inside {
            if let Inside::Element(inside) = inside {
                inside.walk(visit);
            }
        }
    }

    /// The same, to change them.
    pub fn change(&mut self, change: &mut impl FnMut(&mut Self)) {
        change(self);
        for inside in &mut self.inside {
            if let Inside::Element(inside) = inside {
                inside.change(change);
            }
        }
    }

    /// Writes it as HTML.
    pub fn write(&self, out: &mut String, depth: usize) {
        let indent = "  ".repeat(depth);
        let _ = write!(out, "{indent}<{}", self.tag);
        if !self.class.is_empty() {
            // Whoever looks for Tailwind's classes in a file reads them as they are
            // written there.
            let class = escaped(&self.class).replace("[&amp;]", "[&]");
            let _ = write!(out, " class=\"{class}\"");
        }
        for (name, value) in &self.attributes {
            if value.is_empty() && name != "alt" {
                let _ = write!(out, " {name}");
            } else {
                let _ = write!(out, " {name}=\"{}\"", escaped(value));
            }
        }
        out.push('>');
        if self.tag == "img" {
            return;
        }
        if self.is_line {
            for inside in &self.inside {
                match inside {
                    Inside::Words(words) => out.push_str(&escaped(words)),
                    Inside::Break => out.push_str("<br>"),
                    Inside::Drawing(drawing) => out.push_str(drawing),
                    Inside::Element(inside) => inside.write(out, 0),
                }
            }
        } else if !self.inside.is_empty() {
            for inside in &self.inside {
                out.push('\n');
                match inside {
                    Inside::Element(inside) => inside.write(out, depth + 1),
                    Inside::Drawing(drawing) => {
                        let lines = drawing.lines().map(|line| format!("{indent}  {line}"));
                        out.push_str(&lines.collect::<Vec<_>>().join("\n"));
                    }
                    Inside::Words(_) | Inside::Break => {}
                }
            }
            let _ = write!(out, "\n{indent}");
        }
        let _ = write!(out, "</{}>", self.tag);
    }
}

/// Words that a page doesn't take for anything else.
pub(crate) fn escaped(words: &str) -> String {
    let mut out = String::with_capacity(words.len());
    for letter in words.chars() {
        match letter {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\u{a0}' => out.push_str("&nbsp;"),
            letter => out.push(letter),
        }
    }
    out
}

#[cfg(test)]
#[path = "element_tests.rs"]
mod tests;
