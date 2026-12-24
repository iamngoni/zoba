//
//  Zoba
//  css.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Variables as a style sheet, by itself or for Tailwind.

use std::{
    collections::{BTreeSet, HashSet},
    fmt::Write as _,
};

use zoba_file::{Bind, Name, TextValue, Theme, VarValue};

use super::{Tokens, one, uses::Use};
use crate::{
    fonts::font_family,
    names::{Case, Names},
};

/// Which kind of style sheet it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Flavour {
    /// `--ink`
    Plain,
    /// `--color-ink`, from which Tailwind makes `bg-ink` and the others.
    Tailwind,
}

/// What Tailwind takes a variable for, by how its name starts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum Space {
    /// Nothing in particular.
    None,
    Color,
    Spacing,
    Radius,
    Text,
    Tracking,
    Blur,
    Weight,
    Leading,
    Font,
}

impl Space {
    /// How the names in it start, and what people start names with that means
    /// the same.
    const fn starts(self) -> (&'static str, &'static [&'static str]) {
        match self {
            Self::None => ("", &[]),
            Self::Color => ("color-", &["color-", "colors-", "colour-", "colours-"]),
            Self::Spacing => ("spacing-", &["spacing-", "space-"]),
            Self::Radius => ("radius-", &["radius-", "rounded-", "corner-"]),
            Self::Text => ("text-", &["text-", "font-size-", "size-"]),
            Self::Tracking => ("tracking-", &["tracking-", "letter-spacing-"]),
            Self::Blur => ("blur-", &["blur-"]),
            Self::Weight => ("font-weight-", &["font-weight-", "weight-"]),
            Self::Leading => ("leading-", &["leading-", "line-height-"]),
            Self::Font => ("font-", &["font-", "font-family-"]),
        }
    }

    const fn of(own: Use) -> Self {
        match own {
            Use::Space | Use::Size => Self::Spacing,
            Use::Radius => Self::Radius,
            Use::Letters => Self::Text,
            Use::Tracking => Self::Tracking,
            Use::Blur => Self::Blur,
            Use::Weight => Self::Weight,
            Use::Leading => Self::Leading,
            Use::Font => Self::Font,
            _ => Self::None,
        }
    }
}

/// A variable of a style sheet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Property {
    /// What Tailwind takes it for.
    pub space: Space,
    /// Its name, without the dashes in front.
    pub name: String,
    /// Whether its number is in pixels.
    pub is_length: bool,
}

/// Variables with the names a style sheet has for them.
#[derive(Debug)]
pub(crate) struct Sheet<'a> {
    pub tokens: Tokens<'a>,
    pub flavour: Flavour,
    /// For each variable, in the same order. With Tailwind one variable can
    /// stand for several things.
    properties: Vec<Vec<Property>>,
}

impl<'a> Sheet<'a> {
    pub fn new(tokens: Tokens<'a>, flavour: Flavour) -> Self {
        let mut names = Names::default();
        let spaces: Vec<BTreeSet<Space>> = tokens
            .all
            .iter()
            .map(|token| match (flavour, &token.var.value) {
                (Flavour::Tailwind, VarValue::Color(_)) => BTreeSet::from([Space::Color]),
                (Flavour::Tailwind, VarValue::Number(_) | VarValue::Text(_)) => {
                    token.uses.iter().map(|own| Space::of(*own)).collect()
                }
                _ => BTreeSet::from([Space::None]),
            })
            .collect();
        // What people would find if nobody shortened anything.
        let mut plain = Names::default();
        let plain: Vec<String> = tokens
            .all
            .iter()
            .map(|token| plain.property(&token.name))
            .collect();
        let known: HashSet<&str> = plain.iter().map(String::as_str).collect();
        let properties = tokens.all.iter().zip(&spaces).zip(&plain);
        let properties = properties.map(|((token, spaces), plain)| {
            let property = |space: &Space| {
                let (start, same) = space.starts();
                let rest = same.iter().filter_map(|same| plain.strip_prefix(same));
                let short = rest.min_by_key(|rest| rest.len()).filter(|rest| {
                    // `p-4` is 16 pixels to everybody who knows Tailwind.
                    let is_number = rest.starts_with(char::is_numeric);
                    !(rest.is_empty()
                        || known.contains(rest)
                        || (is_number && *space == Space::Spacing))
                });
                let own = format!("{start}{}", short.unwrap_or(plain));
                let mut uses = token.uses.iter();
                Property {
                    space: *space,
                    name: names.property(&own),
                    is_length: uses.all(|own| {
                        // Each space only has to suit what is in it.
                        (flavour == Flavour::Tailwind && Space::of(*own) != *space)
                            || own.is_length()
                    }),
                }
            };
            spaces.iter().map(property).collect()
        });
        let properties = properties.collect();
        Self {
            tokens,
            flavour,
            properties,
        }
    }

    /// The property that stands for a variable when it is used for something.
    pub fn property(&self, at: usize, own: Option<Use>) -> Option<&Property> {
        let all = &self.properties[at];
        let wanted = own.map(Space::of);
        let fitting = all.iter().find(|property| Some(property.space) == wanted);
        fitting.or_else(|| all.first())
    }

    /// What some variables are called.
    pub fn names(&self, these: &BTreeSet<usize>) -> HashSet<String> {
        let all = these.iter().flat_map(|at| &self.properties[*at]);
        all.map(|property| property.name.clone()).collect()
    }

    /// The variables that these follow, in any theme, and themselves.
    pub fn with_followed(&self, used: &BTreeSet<usize>) -> BTreeSet<usize> {
        let mut all = used.clone();
        let mut open: Vec<usize> = used.iter().copied().collect();
        while let Some(at) = open.pop() {
            for theme in self.themes() {
                if let Some(followed) = self.tokens.said(at, &theme).1
                    && all.insert(followed)
                {
                    open.push(followed);
                }
            }
        }
        all
    }

    /// The usual theme, every other one that says one thing, and those that
    /// say two.
    fn themes(&self) -> Vec<Theme> {
        let mut themes = vec![Theme::default()];
        for (axis, values) in &self.tokens.axes {
            themes.extend(values.iter().map(|value| one(axis, value)));
        }
        themes.extend(self.pairs().into_iter().map(|[a, b]| a.with(&b)));
        themes
    }

    fn pairs(&self) -> Vec<[Theme; 2]> {
        let axes = &self.tokens.axes;
        let mut pairs = Vec::new();
        for (at, (first, ones)) in axes.iter().enumerate() {
            for (second, others) in &axes[at + 1..] {
                for value in ones {
                    let own = one(first, value);
                    pairs.extend(others.iter().map(|other| [own.clone(), one(second, other)]));
                }
            }
        }
        pairs
    }

    /// The value of one property in a theme, as a style sheet has it.
    fn value(&self, at: usize, property: &Property, theme: &Theme) -> Option<String> {
        let (_, followed) = self.tokens.said(at, theme);
        let value = self.tokens.value(at, theme)?;
        if let Some(followed) = followed {
            let mut same = self.properties[followed].iter();
            let same = same.find(|other| other.space == property.space);
            if let Some(other) = same.or_else(|| self.properties[followed].first()) {
                return Some(reference(other, property.is_length));
            }
        }
        Some(match value {
            VarValue::Color(Bind::Is(color)) => color.to_string(),
            VarValue::Number(Bind::Is(number)) if property.is_length => format!("{number}px"),
            VarValue::Number(Bind::Is(number)) => number.to_string(),
            VarValue::Toggle(Bind::Is(on)) => u8::from(*on).to_string(),
            VarValue::Text(TextValue::Is(words)) => {
                if self.tokens.all[at].uses.contains(&Use::Font) {
                    font_family(words)
                } else {
                    quoted(words)
                }
            }
            _ => return None,
        })
    }

    /// Writes the variables that are asked for, in every theme.
    pub fn write(&self, only: Option<&BTreeSet<usize>>, wishes: Wishes) -> String {
        let is_wanted = |at: &usize| only.is_none_or(|only| only.contains(at));
        let all: Vec<usize> = (0..self.tokens.all.len()).filter(is_wanted).collect();
        let axes = self.tokens.axes.iter().map(|(axis, values)| {
            let mut vary = self.tokens.that_vary(axis, values);
            vary.retain(|at| is_wanted(at));
            Varying { axis, values, vary }
        });
        let axes: Vec<Varying<'_>> = axes.collect();
        let base = match self.flavour {
            Flavour::Plain => ":root",
            // Without `static` it would leave out those that only a drawing or a
            // script uses.
            Flavour::Tailwind => "@theme static",
        };
        let mut blocks = vec![Block {
            selectors: vec![base.to_owned()],
            lines: self.lines(&all, &Theme::default(), Explains::Yes),
        }];
        self.themes_in(&axes, wishes, &mut blocks);
        blocks.extend(self.where_themes_meet(&all, &axes));
        let mut out = String::new();
        for block in blocks.iter().filter(|block| !block.lines.is_empty()) {
            let start = if out.is_empty() { "" } else { "\n" };
            let selectors = block.selectors.join(",\n");
            let _ = write!(out, "{start}{selectors} {{\n{}}}\n", block.lines);
        }
        if wishes.follows_system {
            out.extend(axes.iter().filter_map(|axis| self.as_the_system(axis)));
        }
        out
    }

    /// A block for every value of every axis.
    fn themes_in(&self, axes: &[Varying<'_>], wishes: Wishes, blocks: &mut Vec<Block>) {
        let several = axes.iter().filter(|axis| !axis.vary.is_empty()).count() > 1;
        for Varying { axis, values, vary } in axes {
            for (place, value) in values.iter().enumerate() {
                let theme = one(axis, value);
                let is_usual = vary.iter().all(|at| !self.tokens.differs(*at, &theme));
                if place == 0 && is_usual && !several {
                    // With nothing else to undo, the first block can say this
                    // too. Tailwind's can't.
                    if self.flavour == Flavour::Plain && !vary.is_empty() {
                        blocks[0].selectors.push(selector(axis, value));
                        continue;
                    }
                    if !wishes.has_nested_themes {
                        continue;
                    }
                }
                blocks.push(Block {
                    selectors: vec![selector(axis, value)],
                    lines: self.lines(vary, &theme, Explains::No),
                });
            }
        }
    }

    /// Blocks for what is different again when two axes say something.
    fn where_themes_meet(&self, all: &[usize], axes: &[Varying<'_>]) -> Vec<Block> {
        let varies = |at: &usize, theme: &Theme| {
            let mut own = axes.iter().filter(|axis| axis.vary.contains(at));
            own.any(|axis| theme.0.contains_key(axis.axis))
        };
        let blocks = self.pairs().into_iter().map(|[first, second]| {
            let both = first.with(&second);
            let is_other = |at: &usize, theme: &Theme| {
                self.tokens.value(*at, theme) != self.tokens.value(*at, &both)
            };
            let is_odd = |at: &&usize| {
                // Either may be inside the other, and the inner one wins.
                let said = [&first, &second].into_iter();
                let said: Vec<&Theme> = said.filter(|theme| varies(at, theme)).collect();
                if said.is_empty() {
                    return is_other(at, &Theme::default());
                }
                said.into_iter().any(|theme| is_other(at, theme))
            };
            let odd: Vec<usize> = all.iter().filter(is_odd).copied().collect();
            let [first, second] = [&first, &second].map(|theme| {
                let said = theme.0.iter().map(|(axis, value)| selector(axis, value));
                said.collect::<String>()
            });
            Block {
                selectors: vec![
                    format!("{first}{second}"),
                    format!("{first} {second}"),
                    format!("{second} {first}"),
                ],
                lines: self.lines(&odd, &both, Explains::No),
            }
        });
        blocks.collect()
    }

    /// Follows the computer's own light or dark, for an axis that has both.
    fn as_the_system(&self, Varying { axis, values, vary }: &Varying<'_>) -> Option<String> {
        let (scheme, value) = system(values)?;
        let theme = one(axis, value);
        let mut lines = String::new();
        for line in self.lines(vary, &theme, Explains::No).lines() {
            let _ = writeln!(lines, "  {line}");
        }
        let axis = Case::Kebab.of(axis);
        (!lines.is_empty()).then(|| {
            format!(
                "\n@media (prefers-color-scheme: {scheme}) {{\n  :root:not([data-{axis}]) \
                 {{\n{lines}  }}\n}}\n"
            )
        })
    }

    /// The lines of a block, which may say what each variable is for.
    fn lines(&self, these: &[usize], theme: &Theme, explains: Explains) -> String {
        let mut out = String::new();
        for at in these {
            for property in &self.properties[*at] {
                let Some(value) = self.value(*at, property, theme) else {
                    continue;
                };
                let words = match explains {
                    Explains::Yes => self.tokens.all[*at].var.about.as_deref(),
                    Explains::No => None,
                };
                let words = words.map(|words| {
                    let words = words.split_whitespace().collect::<Vec<_>>().join(" ");
                    format!(" /* {} */", words.replace("*/", "* /"))
                });
                let words = words.unwrap_or_default();
                let _ = writeln!(out, "  --{}: {value};{words}", property.name);
            }
        }
        out
    }
}

/// Whether each variable is followed by what it is for.
#[derive(Clone, Copy)]
enum Explains {
    Yes,
    No,
}

/// An axis, and the variables that aren't the same for all of its values.
struct Varying<'a> {
    axis: &'a Name,
    values: &'a [Name],
    vary: Vec<usize>,
}

/// Some lines, and what they are for.
struct Block {
    selectors: Vec<String>,
    lines: String,
}

/// What has to be known about where a style sheet is used.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Wishes {
    /// Whether it is light or dark as the computer is, until somebody says
    /// otherwise.
    pub follows_system: bool,
    /// Whether something in the usual theme can be inside another.
    pub has_nested_themes: bool,
}

/// How a style sheet follows a variable, for a length or a plain number.
pub(crate) fn reference(property: &Property, as_length: bool) -> String {
    let name = &property.name;
    if as_length && !property.is_length {
        format!("calc(var(--{name}) * 1px)")
    } else {
        format!("var(--{name})")
    }
}

/// What a part of a page needs to be in a theme.
pub(crate) fn attribute(axis: &str, value: &str) -> (String, String) {
    (format!("data-{}", Case::Kebab.of(axis)), value.to_owned())
}

fn selector(axis: &str, value: &str) -> String {
    let (name, value) = attribute(axis, value);
    format!("[{name}={}]", quoted(&value))
}

/// The value that suits computers that aren't in the usual one of light and
/// dark, and what they call it.
fn system(values: &[Name]) -> Option<(&'static str, &Name)> {
    let scheme = |value: &Name| match &*value.to_lowercase() {
        "light" | "day" => Some("light"),
        "dark" | "night" => Some("dark"),
        _ => None,
    };
    let usual = scheme(values.first()?)?;
    let mut others = values
        .iter()
        .filter_map(|value| Some((scheme(value)?, value)));
    others.find(|(scheme, _)| *scheme != usual)
}

/// Words in quotes.
pub(crate) fn quoted(words: &str) -> String {
    let mut out = String::with_capacity(words.len() + 2);
    out.push('"');
    for letter in words.chars() {
        match letter {
            '"' | '\\' => out.extend(['\\', letter]),
            // The space ends the number.
            letter if letter.is_control() => {
                let _ = write!(out, "\\{:x} ", u32::from(letter));
            }
            letter => out.push(letter),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
#[path = "css_tests.rs"]
mod tests;
