//
//  Zoba
//  about.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What a shader says about the values it takes.
//!
//! Notes in the comment above a `uniform` say what it is for:
//!
//! ```glsl
//! /** @label Dot size
//!  *  @default 32
//!  *  @range 1, 64 */
//! uniform float u_size;
//! ```

use zoba_file::Color;

/// The notes on one uniform.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Notes {
    pub label: Option<String>,
    pub default: Option<String>,
    pub min: Option<f32>,
    pub max: Option<f32>,
    pub is_color: bool,
    pub role: Option<Role>,
}

/// What Zoba itself fills in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Role {
    /// The size of the layer.
    Size,
    /// Seconds since the design was opened.
    Time,
    /// Where the pointer is.
    Pointer,
    /// The layer itself as drawn so far.
    Object,
    /// What is behind the layer.
    Backdrop,
    /// How far each place is from the layer's edge.
    Field,
}

impl Role {
    /// What a name means when there are no notes. These are the names people
    /// use for the same things everywhere.
    fn of_name(name: &str) -> Option<Self> {
        let name = name
            .strip_prefix("u_")
            .or_else(|| name.strip_prefix(['u', 'i']))
            .unwrap_or(name);
        match name.to_ascii_lowercase().as_str() {
            "resolution" => Some(Self::Size),
            "time" | "globaltime" => Some(Self::Time),
            "mouse" => Some(Self::Pointer),
            _ => None,
        }
    }
}

impl Notes {
    /// What the uniform is for, by its notes or else by its name.
    pub fn role(&self, name: &str) -> Option<Role> {
        let has_own = self.default.is_some() || self.min.is_some() || self.is_color;
        self.role
            .or_else(|| Role::of_name(name).filter(|_| !has_own))
    }

    /// The numbers a uniform has when nobody gives it any.
    pub fn numbers(&self) -> Vec<f32> {
        let Some(text) = &self.default else {
            return Vec::new();
        };
        if let Some(numbers) = self.read_one(text) {
            return numbers;
        }
        match text.as_str() {
            "true" => vec![1.0],
            "false" => vec![0.0],
            // `vec2(1, 2)`, `[1, 2]` and `1, 2` are all the same.
            _ => text
                .split_once('(')
                .map_or(text.as_str(), |(_, rest)| rest)
                .split(|letter: char| letter == ',' || letter.is_whitespace())
                .filter_map(|part| part.trim_matches(['[', ']', '(', ')']).parse().ok())
                .collect(),
        }
    }

    /// The numbers in a colour, or a number by itself. `200` is a number,
    /// except where a colour is wanted.
    pub fn read_one(&self, text: &str) -> Option<Vec<f32>> {
        let text = text.trim().trim_matches(['"', '\'']);
        let number = text.parse().ok().filter(|_| !self.is_color);
        number.map(|one| vec![one]).or_else(|| {
            let color = text.parse::<Color>().ok();
            color.map(|color| color_parts(color).to_vec())
        })
    }

    fn read(comment: &str) -> Self {
        let mut notes = Self::default();
        let text = comment
            .lines()
            .map(|line| line.trim().trim_start_matches(['*', '/']).trim())
            .collect::<Vec<_>>()
            .join("\n");
        for note in text.split('@').skip(1) {
            let end = note
                .find(|letter: char| !letter.is_ascii_alphanumeric())
                .unwrap_or(note.len());
            let (name, rest) = note.split_at(end);
            let rest = rest.trim_start_matches([' ', ':', '=']);
            let rest = rest.lines().next().unwrap_or("").trim();
            let number = || rest.trim_end_matches(',').parse().ok();
            match name.to_ascii_lowercase().as_str() {
                "label" => notes.label = Some(rest.to_owned()).filter(|label| !label.is_empty()),
                "default" => notes.default = Some(rest.to_owned()),
                "min" => notes.min = number(),
                "max" => notes.max = number(),
                "range" => {
                    let mut ends = rest
                        .split(|letter: char| {
                            letter.is_whitespace() || matches!(letter, ',' | '[' | ']' | '(' | ')')
                        })
                        .filter_map(|part| part.parse().ok());
                    (notes.min, notes.max) = (ends.next(), ends.next());
                }
                "color" | "colour" => notes.is_color = true,
                "resolution" | "size" => notes.role = Some(Role::Size),
                "time" => notes.role = Some(Role::Time),
                "mouse" | "pointer" => notes.role = Some(Role::Pointer),
                "content" | "object" => notes.role = Some(Role::Object),
                "backdrop" | "background" => notes.role = Some(Role::Backdrop),
                "sdf" => notes.role = Some(Role::Field),
                _ => {}
            }
        }
        notes
    }
}

/// Red, green, blue and alpha from 0 to 1.
pub(super) fn color_parts(color: Color) -> [f32; 4] {
    [color.r, color.g, color.b, color.a].map(|part| f32::from(part) / 255.0)
}

/// The notes on each uniform in a shader, by its name.
pub(super) fn notes(source: &str) -> Vec<(String, Notes)> {
    let mut found: Vec<(String, Notes)> = Vec::new();
    let mut comment = String::new();
    // How many uniforms the statement before had, while still on its line.
    let mut same_line = 0;
    let mut rest = source;
    while !rest.is_empty() {
        if let Some(text) = rest.strip_prefix("/*") {
            let end = text.find("*/").unwrap_or(text.len());
            comment.push_str(&text[..end]);
            comment.push('\n');
            rest = text.get(end + 2..).unwrap_or("");
        } else if rest.starts_with("//") {
            let end = rest.find('\n').unwrap_or(rest.len());
            comment.push_str(&rest[2..end]);
            comment.push('\n');
            rest = &rest[end..];
        } else if rest.starts_with(char::is_whitespace) {
            if rest.starts_with('\n') {
                same_line = 0;
            }
            let end = rest.chars().next().map_or(1, char::len_utf8);
            rest = &rest[end..];
            continue;
        } else {
            // A statement, up to the next comment or the end of it.
            let end = rest
                .find([';', '{', '}'])
                .map_or(rest.len(), |end| end + 1)
                .min(rest.find("/*").unwrap_or(rest.len()))
                .min(rest.find("//").unwrap_or(rest.len()))
                .max(1);
            let end = (end..=rest.len()).find(|end| rest.is_char_boundary(*end));
            let (statement, after) = rest.split_at(end.unwrap_or(rest.len()));
            let names = uniforms(statement);
            same_line = names.len();
            let notes = Notes::read(&comment);
            found.extend(names.into_iter().map(|name| (name, notes.clone())));
            if statement.ends_with([';', '{', '}']) || same_line > 0 {
                comment.clear();
            }
            rest = after;
            continue;
        }
        // A comment that ends the line of a uniform is about it too.
        let ends_line = rest
            .lines()
            .next()
            .is_none_or(|line| line.trim().is_empty());
        if same_line > 0 && ends_line && comment.contains('@') {
            let more = Notes::read(&std::mem::take(&mut comment));
            let from = found.len() - same_line;
            for (_, notes) in &mut found[from..] {
                notes.add(&more);
            }
        }
    }
    found
}

impl Notes {
    fn add(&mut self, more: &Self) {
        let Self {
            label,
            default,
            min,
            max,
            is_color,
            role,
        } = more.clone();
        self.label = self.label.take().or(label);
        self.default = self.default.take().or(default);
        self.min = self.min.or(min);
        self.max = self.max.or(max);
        self.is_color |= is_color;
        self.role = self.role.or(role);
    }
}

/// The names a statement declares as uniforms.
fn uniforms(statement: &str) -> Vec<String> {
    let mut words = statement
        .split(|letter: char| letter.is_whitespace() || letter == ';')
        .filter(|word| !word.is_empty());
    if words.next() != Some("uniform") {
        return Vec::new();
    }
    let words: Vec<_> = words
        .filter(|word| !matches!(*word, "highp" | "mediump" | "lowp"))
        .skip(1)
        .collect();
    words
        .join(" ")
        .split(',')
        .map(|name| name.split('[').next().unwrap_or("").trim().to_owned())
        .filter(|name| !name.is_empty())
        .collect()
}

#[cfg(test)]
#[path = "about_tests.rs"]
mod tests;
