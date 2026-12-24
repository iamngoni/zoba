//
//  Zoba
//  tag.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! The elements an SVG is made of.

use std::{
    collections::{HashMap, HashSet},
    fmt::Write as _,
};

use skia_safe::Matrix;

/// An element, with what is said about it and what is in it.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Tag {
    pub name: &'static str,
    pub attrs: Vec<(&'static str, String)>,
    pub inside: Vec<Self>,
    /// Words between its ends. An element with words has nothing else in it.
    pub words: String,
}

impl Tag {
    pub fn new(name: &'static str) -> Self {
        Self {
            name,
            ..Self::default()
        }
    }

    /// The same with something said about it.
    pub fn with(mut self, name: &'static str, value: impl Into<String>) -> Self {
        self.put(name, value);
        self
    }

    /// The same with a number said about it.
    pub fn at(self, name: &'static str, value: f32) -> Self {
        self.with(name, number(value))
    }

    /// The same with a number that is only worth saying when it isn't what
    /// everybody takes it to be.
    pub fn unless(self, usual: f32, name: &'static str, value: f32) -> Self {
        let said = number(value);
        if said == number(usual) {
            return self;
        }
        self.with(name, said)
    }

    /// Says something, in the place of what was said before.
    pub fn put(&mut self, name: &'static str, value: impl Into<String>) {
        let value = value.into();
        match self.attrs.iter_mut().find(|(known, _)| *known == name) {
            Some((_, old)) => *old = value,
            None => self.attrs.push((name, value)),
        }
    }

    /// Says something before everything else.
    pub fn put_first(&mut self, name: &'static str, value: impl Into<String>) {
        self.attrs.retain(|(known, _)| *known != name);
        self.attrs.insert(0, (name, value.into()));
    }

    pub fn get(&self, name: &str) -> Option<&str> {
        let found = self.attrs.iter().find(|(known, _)| *known == name);
        found.map(|(_, value)| value.as_str())
    }

    pub fn has(&self, name: &str) -> bool {
        self.get(name).is_some()
    }

    pub fn holding(mut self, inside: Vec<Self>) -> Self {
        self.inside = inside;
        self
    }

    pub fn saying(mut self, words: &str) -> Self {
        words.clone_into(&mut self.words);
        self
    }

    /// Writes it, with what is in it further to the right.
    pub fn write(&self, out: &mut String, depth: usize) {
        let room = depth * 2;
        _ = write!(out, "{:room$}<{}", "", self.name);
        for (name, value) in &self.attrs {
            _ = write!(out, " {name}=\"");
            escape(value, true, out);
            out.push('"');
        }
        if !self.words.is_empty() {
            out.push('>');
            escape(&self.words, false, out);
            _ = writeln!(out, "</{}>", self.name);
        } else if self.inside.is_empty() {
            out.push_str("/>\n");
        } else if self.name == "text" {
            // Spaces between its lines would be seen.
            out.push('>');
            for tag in &self.inside {
                let mut line = String::new();
                tag.write(&mut line, 0);
                out.push_str(line.trim_end_matches('\n'));
            }
            out.push_str("</text>\n");
        } else {
            out.push_str(">\n");
            for tag in &self.inside {
                tag.write(out, depth + 1);
            }
            _ = writeln!(out, "{:room$}</{}>", "", self.name);
        }
    }
}

/// Words in the letters XML allows. In a value, the end of a line would turn
/// into a space.
fn escape(words: &str, is_value: bool, out: &mut String) {
    for letter in words.chars() {
        match letter {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' if is_value => out.push_str("&quot;"),
            '\n' if is_value => out.push_str("&#10;"),
            '\n' | '\t' => out.push(letter),
            // There is no way to write these.
            letter if letter.is_control() || matches!(letter, '\u{fffe}' | '\u{ffff}') => {}
            letter => out.push(letter),
        }
    }
}

/// A number without more digits than anybody can see.
pub(super) fn number(value: f32) -> String {
    rounded(value, 1_000.0)
}

/// A number other numbers are multiplied by.
pub(super) fn factor(value: f32) -> String {
    rounded(value, 1_000_000.0)
}

fn rounded(value: f32, parts: f64) -> String {
    if !value.is_finite() {
        return "0".to_owned();
    }
    // Adding nothing turns -0 into 0.
    ((f64::from(value) * parts).round() / parts + 0.0).to_string()
}

/// How something is moved, turned and stretched.
pub(super) fn matrix(matrix: &Matrix) -> String {
    let (x, y) = (matrix.translate_x(), matrix.translate_y());
    if matrix.is_translate() {
        return format!("translate({} {})", number(x), number(y));
    }
    let [a, b, c, d] = [
        matrix.scale_x(),
        matrix.skew_y(),
        matrix.skew_x(),
        matrix.scale_y(),
    ]
    .map(factor);
    format!("matrix({a} {b} {c} {d} {} {})", number(x), number(y))
}

/// What elements refer to: gradients, pictures, clips, masks and filters. Two
/// that are the same are written once.
#[derive(Default)]
pub(super) struct Defs {
    pub tags: Vec<Tag>,
    /// What every ID ends with, so two drawings can be put on the same web
    /// page.
    own: String,
    known: HashMap<String, String>,
    names: HashSet<String>,
    counts: HashMap<&'static str, usize>,
}

impl Defs {
    pub fn new(own: &str) -> Self {
        Self {
            own: slug(own),
            ..Self::default()
        }
    }

    /// The ID of something like this.
    pub fn add(&mut self, kind: &'static str, tag: Tag) -> String {
        let mut key = String::new();
        tag.write(&mut key, 0);
        self.keyed(kind, &key, || tag)
    }

    /// The ID of what goes by this name, which is only made the first time.
    pub fn keyed(&mut self, kind: &'static str, key: &str, make: impl FnOnce() -> Tag) -> String {
        if let Some(id) = self.known.get(key) {
            return id.clone();
        }
        let id = self.new_id(kind);
        let mut tag = make();
        tag.put_first("id", id.clone());
        self.tags.push(tag);
        self.known.insert(key.to_owned(), id.clone());
        id
    }

    pub fn has(&self, key: &str) -> bool {
        self.known.contains_key(key)
    }

    /// An ID nothing else has.
    pub fn new_id(&mut self, kind: &'static str) -> String {
        let count = self.counts.entry(kind).or_default();
        *count += 1;
        let id = format!("{kind}{count}-{}", self.own);
        self.names.insert(id.clone());
        id
    }

    /// An ID for a layer with this name.
    pub fn name(&mut self, name: &str) -> String {
        let name = slug(name);
        let mut id = name.clone();
        let mut number = 2;
        while !self.names.insert(id.clone()) {
            id = format!("{name}-{number}");
            number += 1;
        }
        id
    }
}

/// How something is referred to.
pub(super) fn url(id: &str) -> String {
    format!("url(#{id})")
}

/// A name in small letters, digits and hyphens, that starts with a letter.
fn slug(name: &str) -> String {
    let small = name.to_lowercase();
    let parts = small.split(|letter: char| !letter.is_alphanumeric());
    let parts: Vec<&str> = parts.filter(|part| !part.is_empty()).collect();
    let slug: String = parts.join("-").chars().take(60).collect();
    let slug = slug.trim_end_matches('-');
    if slug.starts_with(|letter: char| letter.is_alphabetic()) {
        slug.to_owned()
    } else {
        format!("layer-{slug}").trim_end_matches('-').to_owned()
    }
}

#[cfg(test)]
#[path = "tag_tests.rs"]
mod tests;
