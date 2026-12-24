//
//  Zoba
//  code.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Variables as constants for Dart, Swift and Rust.
//!
//! Each language gets one type with a field for every variable, and one
//! constant for every theme. A variable that follows another has its value
//! written out, because a constant can't follow anything.

use std::fmt::Write as _;

use zoba_file::{Bind, Color, Real, TextValue, Theme, VarValue};

use super::{Tokens, one};
use crate::names::{Case, Names};

/// The most themes that are written. More axes than this have too many
/// combinations for anybody.
const MOST_THEMES: usize = 16;

/// A value that a constant can have.
#[derive(Clone, Debug, PartialEq)]
enum Plain {
    Color(Color),
    Number(Real),
    Words(String),
    Switch(bool),
}

impl Plain {
    fn of(value: &VarValue) -> Option<Self> {
        match value {
            VarValue::Color(Bind::Is(color)) => Some(Self::Color(*color)),
            VarValue::Number(Bind::Is(number)) => Some(Self::Number(*number)),
            VarValue::Text(TextValue::Is(words)) => Some(Self::Words(words.to_string())),
            VarValue::Toggle(Bind::Is(on)) => Some(Self::Switch(*on)),
            _ => None,
        }
    }

    /// A word for what it is.
    const fn kind(&self) -> &'static str {
        match self {
            Self::Color(_) => "color",
            Self::Number(_) => "number",
            Self::Words(_) => "text",
            Self::Switch(_) => "flag",
        }
    }
}

/// One variable in every theme.
#[derive(Debug)]
struct Field {
    name: String,
    about: Option<String>,
    /// One for each theme, in order.
    values: Vec<Plain>,
}

/// Variables as a type of a language.
#[derive(Debug)]
struct Fields {
    /// The name of the type.
    title: String,
    /// The name of each theme's constant, and what the theme is called.
    themes: Vec<(String, String)>,
    all: Vec<Field>,
}

/// Every combination of what the axes can be, the usual one first, and
/// whether some were left out.
pub(crate) fn themes(tokens: &Tokens<'_>) -> (Vec<Theme>, bool) {
    let mut themes = vec![Theme::default()];
    for (axis, values) in &tokens.axes {
        let with = |theme: &Theme| {
            let values = values.iter().map(|value| theme.with(&one(axis, value)));
            values.collect::<Vec<_>>()
        };
        themes = themes.iter().flat_map(with).collect();
    }
    let is_cut = themes.len() > MOST_THEMES;
    themes.truncate(MOST_THEMES);
    (themes, is_cut)
}

impl Fields {
    fn new(tokens: &Tokens<'_>, title: &str, case: Case, constants: Case) -> Self {
        let themes = themes(tokens).0;
        let mut names = Names::default();
        let called = |theme: &Theme| {
            let said: Vec<&str> = theme.0.values().map(|value| &**value).collect();
            if said.is_empty() {
                "standard".to_owned()
            } else {
                said.join(" ")
            }
        };
        let named: Vec<(String, String)> = themes
            .iter()
            .map(|theme| {
                let called = called(theme);
                (names.give(&called, "theme", constants), called)
            })
            .collect();
        let mut names = Names::without(named.iter().map(|(name, _)| name.as_str()));
        let mut all = Vec::with_capacity(tokens.own);
        // Libraries have files of their own.
        for (at, token) in tokens.all.iter().enumerate().take(tokens.own) {
            let values = themes
                .iter()
                .map(|theme| Plain::of(tokens.value(at, theme)?));
            let Some(values) = values.collect::<Option<Vec<Plain>>>() else {
                continue;
            };
            let kind = values.first().map_or("value", Plain::kind);
            let words = token.var.about.as_deref();
            all.push(Field {
                name: names.give(&token.name, kind, case),
                about: words.map(|words| words.split_whitespace().collect::<Vec<_>>().join(" ")),
                values,
            });
        }
        Self {
            title: Names::default().give(title, "tokens", Case::Pascal),
            themes: named,
            all,
        }
    }

    /// The fields with one theme's values.
    fn within(&self, theme: usize) -> impl Iterator<Item = (&Field, &Plain)> {
        let all = self.all.iter();
        all.filter_map(move |field| field.values.get(theme).map(|value| (field, value)))
    }
}

/// Words in quotes, with what a language can't have between them written
/// another way.
fn in_quotes(words: &str, quote: char, also: &[char]) -> String {
    let mut out = String::with_capacity(words.len() + 2);
    out.push(quote);
    for letter in words.chars() {
        match letter {
            '\n' => out.push_str("\\n"),
            letter if letter == quote || letter == '\\' || also.contains(&letter) => {
                out.extend(['\\', letter]);
            }
            letter if letter.is_control() => {
                let _ = write!(out, "\\u{{{:x}}}", u32::from(letter));
            }
            letter => out.push(letter),
        }
    }
    out.push(quote);
    out
}

fn in_dart(value: &Plain) -> String {
    match value {
        Plain::Color(Color { r, g, b, a }) => format!("Color(0x{a:02X}{r:02X}{g:02X}{b:02X})"),
        Plain::Number(number) => number.to_string(),
        Plain::Words(words) => in_quotes(words, '\'', &['$']),
        Plain::Switch(on) => on.to_string(),
    }
}

/// Variables for Flutter. They need nothing but its widgets, so they suit
/// apps that have their own look.
pub(crate) fn dart(tokens: &Tokens<'_>, title: &str, heading: &str) -> String {
    let fields = Fields::new(tokens, title, Case::Camel, Case::Camel);
    let name = &fields.title;
    let mut out = format!("// {heading}\n\n");
    if fields
        .within(0)
        .any(|(_, value)| matches!(value, Plain::Number(_)))
    {
        out.push_str("import 'dart:ui' show lerpDouble;\n\n");
    }
    out.push_str("import 'package:flutter/widgets.dart';\n\n");
    let _ = writeln!(out, "@immutable\nclass {name} {{\n  const {name}({{");
    for field in &fields.all {
        let _ = writeln!(out, "    required this.{},", field.name);
    }
    out.push_str("  });\n");
    for (field, value) in fields.within(0) {
        out.push('\n');
        if let Some(about) = &field.about {
            let _ = writeln!(out, "  /// {about}");
        }
        let kind = match value {
            Plain::Color(_) => "Color",
            Plain::Number(_) => "double",
            Plain::Words(_) => "String",
            Plain::Switch(_) => "bool",
        };
        let _ = writeln!(out, "  final {kind} {};", field.name);
    }
    for (at, (theme, _)) in fields.themes.iter().enumerate() {
        let _ = writeln!(out, "\n  static const {theme} = {name}(");
        for (field, value) in fields.within(at) {
            let _ = writeln!(out, "    {}: {},", field.name, in_dart(value));
        }
        out.push_str("  );\n");
    }
    out.push_str("\n  /// Every theme, by what it is called in the design.\n");
    let pair = |(theme, called): &(String, String)| {
        let called = in_quotes(called, '\'', &['$']);
        format!("{called}: {theme}")
    };
    let pairs: Vec<String> = fields.themes.iter().map(pair).collect();
    let start = format!("  static const themes = <String, {name}>{{");
    let line = format!("{start}{}}};\n\n", pairs.join(", "));
    // Dart's formatter does the same.
    if line.trim_end().chars().count() <= 80 {
        out.push_str(&line);
    } else {
        let _ = writeln!(out, "{start}\n    {},\n  }};\n", pairs.join(",\n    "));
    }
    out.push_str(&dart_between(&fields));
    out.push_str("}\n");
    out
}

/// What changes one theme into another bit by bit.
fn dart_between(fields: &Fields) -> String {
    let name = &fields.title;
    let mut out = format!(
        "  /// Something between two themes, to change from one to the other.\n  static {name} \
         lerp({name} from, {name} to, double t) {{\n    return {name}(\n"
    );
    for (field, value) in fields.within(0) {
        let field = &field.name;
        let between = match value {
            Plain::Color(_) => format!("Color.lerp(from.{field}, to.{field}, t)!"),
            Plain::Number(_) => format!("lerpDouble(from.{field}, to.{field}, t)!"),
            Plain::Words(_) | Plain::Switch(_) => {
                format!("t < 0.5 ? from.{field} : to.{field}")
            }
        };
        let _ = writeln!(out, "      {field}: {between},");
    }
    out.push_str("    );\n  }\n");
    out
}

/// Variables for `SwiftUI`, with a place in its environment.
pub(crate) fn swift(tokens: &Tokens<'_>, title: &str, heading: &str) -> String {
    let fields = Fields::new(tokens, title, Case::Camel, Case::Camel);
    let name = &fields.title;
    let kind = |value: &Plain| match value {
        Plain::Color(_) => "Color",
        Plain::Number(_) => "CGFloat",
        Plain::Words(_) => "String",
        Plain::Switch(_) => "Bool",
    };
    let written = |value: &Plain| match value {
        Plain::Color(Color { r, g, b, a: 255 }) => {
            format!("Color(.sRGB, red: {r} / 255, green: {g} / 255, blue: {b} / 255)")
        }
        Plain::Color(Color { r, g, b, a }) => format!(
            "Color(.sRGB, red: {r} / 255, green: {g} / 255, blue: {b} / 255, opacity: {a} / 255)"
        ),
        Plain::Number(number) => number.to_string(),
        Plain::Words(words) => in_quotes(words, '"', &[]),
        Plain::Switch(on) => on.to_string(),
    };
    let mut out = format!("// {heading}\n\nimport SwiftUI\n\nstruct {name}: Sendable {{\n");
    for (field, value) in fields.within(0) {
        if let Some(about) = &field.about {
            let _ = writeln!(out, "    /// {about}");
        }
        let _ = writeln!(out, "    var {}: {}", field.name, kind(value));
    }
    for (at, (theme, _)) in fields.themes.iter().enumerate() {
        let _ = writeln!(out, "\n    static let {theme} = {name}(");
        let all: Vec<String> = fields
            .within(at)
            .map(|(field, value)| format!("        {}: {}", field.name, written(value)))
            .collect();
        let _ = writeln!(out, "{}\n    )", all.join(",\n"));
    }
    let usual = fields.themes.first().map_or("standard", |(name, _)| name);
    let entry = Case::Camel.of(title);
    let _ = write!(
        out,
        "}}\n\nextension EnvironmentValues {{\n    @Entry var {entry}: {name} = .{usual}\n}}\n"
    );
    out
}

/// Variables for Rust. A colour is a number such as `0x17231FFF`, which is
/// what GPUI's `rgba` takes.
pub(crate) fn rust(tokens: &Tokens<'_>, title: &str, heading: &str) -> String {
    let fields = Fields::new(tokens, title, Case::Snake, Case::Shout);
    let name = &fields.title;
    let kind = |value: &Plain| match value {
        Plain::Color(_) => "u32",
        Plain::Number(_) => "f32",
        Plain::Words(_) => "&'static str",
        Plain::Switch(_) => "bool",
    };
    let written = |value: &Plain| match value {
        Plain::Color(Color { r, g, b, a }) => format!("0x{r:02X}{g:02X}{b:02X}{a:02X}"),
        Plain::Number(number) => format!("{:?}", number.to_f32()),
        Plain::Words(words) => in_quotes(words, '"', &[]),
        Plain::Switch(on) => on.to_string(),
    };
    let mut out = format!(
        "//! {heading}\n\n/// Every variable in one theme. Colours are red, green, blue and how \
         solid\n/// they are, a byte each.\n#[derive(Clone, Copy, Debug, PartialEq)]\npub struct \
         {name} {{\n"
    );
    for (field, value) in fields.within(0) {
        if let Some(about) = &field.about {
            let _ = writeln!(out, "    /// {about}");
        }
        let _ = writeln!(out, "    pub {}: {},", field.name, kind(value));
    }
    let _ = writeln!(out, "}}\n\nimpl {name} {{");
    for (at, (theme, called)) in fields.themes.iter().enumerate() {
        let start = if at == 0 { "" } else { "\n" };
        let _ = writeln!(
            out,
            "{start}    /// The theme `{called}`.\n    pub const {theme}: Self = Self {{"
        );
        for (field, value) in fields.within(at) {
            let _ = writeln!(out, "        {}: {},", field.name, written(value));
        }
        out.push_str("    };\n");
    }
    out.push_str("}\n");
    out
}

#[cfg(test)]
#[path = "code_tests.rs"]
mod tests;
