//
//  Zoba
//  header.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Reads the comment a script starts with, which says what it takes:
//!
//! ```js
//! /**
//!  * @input count: number = 12 [3, 40]  How many bars there are
//!  * @input color: color = $accent or #2F6BFF
//!  * @input shape: enum("round", "square") = "round"
//!  */
//! ```
//!
//! Scripts written for Pen say which version of its format they are for, with
//! `@schema`, and that is how they are told apart.

use serde_json::{Value as Json, json};
use zoba_file::{Input, Inputs, JsonMap, Name, Real};

use crate::{ScriptError, ScriptErrorKind};

const KINDS: &str =
    "number, numbers, string, boolean, color, image, ref or enum(\"one\", \"another\")";

/// What a script says about itself.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Header {
    /// The version of Pen's format its layers are in. `None` for a script of
    /// Zoba's.
    pub schema: Option<String>,
    /// What it takes.
    pub inputs: Vec<ScriptInput>,
}

/// Something a script takes.
#[derive(Clone, Debug, PartialEq)]
pub struct ScriptInput {
    /// Its name in the script.
    pub name: Name,
    /// What goes in it.
    pub kind: ScriptInputKind,
    /// What it is when a layer doesn't say.
    pub default: Option<Input>,
    /// What it is then in a design that has no such variable.
    pub fallback: Option<Input>,
    /// What it does, in a few words. Often empty.
    pub about: String,
}

/// What goes in an input of a script.
#[derive(Clone, Debug, PartialEq)]
pub enum ScriptInputKind {
    /// A number.
    Number {
        /// The least it makes sense to set.
        min: Option<f64>,
        /// The most.
        max: Option<f64>,
        /// How far apart the numbers are that make sense.
        step: Option<f64>,
    },
    /// Several numbers.
    Numbers,
    /// Words.
    Text,
    /// On or off.
    Toggle,
    /// A colour.
    Color,
    /// A picture in the file.
    Picture,
    /// A component.
    Component,
    /// One of these words.
    Choice(Vec<String>),
}

impl Header {
    /// Reads the comments a script starts with.
    ///
    /// # Errors
    ///
    /// When an `@input` line can't be understood, with the line.
    pub fn read(source: &str) -> Result<Self, ScriptError> {
        let mut header = Self::default();
        let mut in_block = false;
        for (index, line) in source.lines().enumerate() {
            let mut line = line.trim();
            if !in_block {
                if line.is_empty() {
                    continue;
                }
                if let Some(rest) = line.strip_prefix("//") {
                    line = rest;
                } else if let Some(rest) = line.strip_prefix("/*") {
                    in_block = true;
                    line = rest;
                } else {
                    break;
                }
            }
            if in_block && let Some((words, _)) = line.split_once("*/") {
                in_block = false;
                line = words;
            }
            let line = line.trim_start_matches(['*', '/']).trim();
            if let Some(schema) = line.strip_prefix("@schema") {
                header.schema = Some(schema.trim().to_owned());
            } else if let Some(input) = line.strip_prefix("@input") {
                let input = ScriptInput::read(input).map_err(|message| {
                    ScriptError::new(ScriptErrorKind::Header, message).on(Some(index + 1))
                })?;
                header.inputs.retain(|known| known.name != input.name);
                header.inputs.push(input);
            }
        }
        Ok(header)
    }

    /// What a script is given: what its layer says, or else what the script
    /// says itself. `variable` looks up what a `$name` comes to, and `notes`
    /// gets whatever doesn't fit.
    pub(crate) fn given(
        &self,
        inputs: &Inputs,
        mut variable: impl FnMut(&str) -> Option<Json>,
        notes: &mut Vec<String>,
    ) -> JsonMap {
        let mut given = JsonMap::new();
        for (name, input) in inputs {
            if !self.inputs.iter().any(|known| known.name == *name) {
                notes.push(self.unknown(name));
                given.insert(name.to_string(), json_of(input));
            }
        }
        for known in &self.inputs {
            let asked = inputs.get(&known.name).map(json_of);
            let fitting = asked.and_then(|asked| {
                let fits = known.kind.fit(&asked);
                if fits.is_none() {
                    notes.push(format!(
                        "`{}` has to be {}, not {asked}",
                        known.name,
                        known.kind.described()
                    ));
                }
                fits
            });
            let value = fitting.unwrap_or_else(|| {
                let own = match &known.default {
                    Some(Input::Var(name)) => {
                        variable(name).or_else(|| known.fallback.as_ref().map(json_of))
                    }
                    Some(input) => Some(json_of(input)),
                    None => None,
                };
                own.and_then(|own| known.kind.fit(&own))
                    .unwrap_or_else(|| known.kind.empty())
            });
            given.insert(known.name.to_string(), value);
        }
        given
    }

    fn unknown(&self, name: &str) -> String {
        let names: Vec<_> = self.inputs.iter().map(|input| &*input.name).collect();
        if names.is_empty() {
            return format!("It has no `{name}`: its first comment doesn't list any inputs");
        }
        format!("It has no `{name}`, only {}", names.join(", "))
    }
}

impl ScriptInput {
    /// Reads what follows `@input`.
    fn read(line: &str) -> Result<Self, String> {
        let shape =
            || format!("an input is written like `@input count: number = 12`, not `@input{line}`");
        let (name, rest) = line.split_once(':').ok_or_else(shape)?;
        let name = name.trim();
        if name.is_empty() || name.contains(char::is_whitespace) {
            return Err(shape());
        }
        let (mut kind, rest) = ScriptInputKind::read(rest.trim_start())?;
        let rest = rest.trim_start();
        let start = |kind: &ScriptInputKind, rest| {
            let start = kind.default(rest);
            start.ok_or_else(|| {
                let kind = kind.described();
                format!("`{name}` has to start as {kind}, not `{}`", rest.trim())
            })
        };
        let (mut default, mut fallback, mut rest) = (None, None, rest);
        if let Some(own) = rest.strip_prefix('=') {
            let (first, more) = start(&kind, own.trim_start())?;
            rest = more;
            if matches!(first, Input::Var(_))
                && let Some(other) = more.trim_start().strip_prefix("or ")
            {
                let (other, more) = start(&kind, other.trim_start())?;
                (fallback, rest) = (Some(other), more);
            }
            default = Some(first);
        }
        let mut about = rest.trim();
        if let ScriptInputKind::Number { min, max, step } = &mut kind
            && let Some((range, rest)) = range(about)
        {
            [*min, *max, *step] = range;
            about = rest.trim();
        }
        Ok(Self {
            name: name.into(),
            kind,
            default,
            fallback,
            about: about.to_owned(),
        })
    }
}

/// Splits off `[least, most]` or `[least, most, step]`.
fn range(text: &str) -> Option<([Option<f64>; 3], &str)> {
    let (inside, rest) = text.strip_prefix('[')?.split_once(']')?;
    let mut range = [None; 3];
    let numbers = inside.split(',').map(|number| number.trim().parse().ok());
    for (slot, number) in range.iter_mut().zip(numbers) {
        *slot = Some(number?);
    }
    Some((range, rest))
}

/// Splits off the first word, or words in quotes.
fn word(text: &str) -> Option<(String, &str)> {
    let quote = text.chars().next()?;
    if quote == '"' || quote == '\'' {
        let mut word = String::new();
        let mut letters = text.char_indices().skip(1);
        while let Some((at, letter)) = letters.next() {
            match letter {
                '\\' => match letters.next()?.1 {
                    'n' => word.push('\n'),
                    't' => word.push('\t'),
                    other => word.push(other),
                },
                _ if letter == quote => return Some((word, &text[at + letter.len_utf8()..])),
                _ => word.push(letter),
            }
        }
        return None;
    }
    let mut depth = 0_usize;
    let end = text.find(|letter: char| {
        match letter {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            _ => {}
        }
        depth == 0 && (letter.is_whitespace() || letter == ',')
    });
    let (word, rest) = text.split_at(end.unwrap_or(text.len()));
    (!word.is_empty()).then(|| (word.to_owned(), rest))
}

impl ScriptInputKind {
    /// Splits off the type.
    fn read(text: &str) -> Result<(Self, &str), String> {
        let end = text
            .find(|letter: char| !letter.is_ascii_alphanumeric())
            .unwrap_or(text.len());
        let (name, rest) = text.split_at(end);
        let kind = match name {
            "number" | "int" | "float" => Self::Number {
                min: None,
                max: None,
                step: None,
            },
            "numbers" => Self::Numbers,
            "string" | "text" => Self::Text,
            "boolean" | "bool" | "toggle" => Self::Toggle,
            "color" | "colour" => Self::Color,
            "image" | "picture" => Self::Picture,
            "ref" | "component" => Self::Component,
            "enum" | "choice" => {
                let wrong = || {
                    "the words to choose from are written like enum(\"one\", \"another\")"
                        .to_owned()
                };
                let mut rest = rest.trim_start().strip_prefix('(').ok_or_else(wrong)?;
                let mut words = Vec::new();
                loop {
                    rest = rest.trim_start_matches([',', ' ']);
                    if let Some(rest) = rest.strip_prefix(')') {
                        if words.is_empty() {
                            return Err(wrong());
                        }
                        return Ok((Self::Choice(words), rest));
                    }
                    // A word without quotes would run on into the bracket.
                    let bare = rest.find([',', ')']).unwrap_or(rest.len());
                    let (word, more) = if rest.starts_with(['"', '\'']) {
                        word(rest).ok_or_else(wrong)?
                    } else {
                        (rest[..bare].trim().to_owned(), &rest[bare..])
                    };
                    if word.is_empty() {
                        return Err(wrong());
                    }
                    words.push(word);
                    rest = more;
                }
            }
            _ => return Err(format!("`{name}` isn't a type. Use {KINDS}")),
        };
        Ok((kind, rest))
    }

    /// Splits off what an input starts as.
    fn default<'t>(&self, text: &'t str) -> Option<(Input, &'t str)> {
        if let Some(name) = text.strip_prefix('$') {
            let end = name.find(char::is_whitespace).unwrap_or(name.len());
            return (end > 0).then(|| (Input::Var(name[..end].into()), &name[end..]));
        }
        if *self == Self::Numbers {
            let (inside, rest) = match text.strip_prefix('[') {
                Some(text) => text.split_once(']')?,
                None => (text, ""),
            };
            if inside.trim().is_empty() {
                return Some((Input::Numbers(Vec::new()), rest));
            }
            let numbers = inside.split(',').map(|number| real(number.trim()));
            return Some((Input::Numbers(numbers.collect::<Option<_>>()?), rest));
        }
        let is_quoted = text.starts_with(['"', '\'']);
        if *self == Self::Text && !is_quoted {
            return Some((Input::Text(text.trim().into()), ""));
        }
        let (word, rest) = word(text)?;
        let input = match self {
            Self::Number { .. } => Input::Number(real(&word)?),
            Self::Toggle => Input::Toggle(word.parse().ok()?),
            Self::Choice(words) if !words.contains(&word) => return None,
            _ => Input::Text(word.into()),
        };
        Some((input, rest))
    }

    /// A value as this type, when it can be.
    fn fit(&self, value: &Json) -> Option<Json> {
        let text = value.as_str();
        match self {
            Self::Number { .. } => match text {
                Some(text) => real(text.trim()).map(Real::to_json),
                None => value.is_number().then(|| value.clone()),
            },
            Self::Numbers => {
                if value.is_number() {
                    return Some(json!([value]));
                }
                if let Some(text) = text {
                    let numbers = text.split([',', ' ']).filter(|number| !number.is_empty());
                    return numbers
                        .map(|number| real(number).map(Real::to_json))
                        .collect();
                }
                value.is_array().then(|| value.clone())
            }
            Self::Toggle => match text {
                Some("true") => Some(json!(true)),
                Some("false") => Some(json!(false)),
                Some(_) => None,
                None => value.is_boolean().then(|| value.clone()),
            },
            Self::Text => match value {
                Json::String(_) => Some(value.clone()),
                Json::Number(_) | Json::Bool(_) => Some(json!(value.to_string())),
                _ => None,
            },
            Self::Choice(words) => {
                let fits = |text: &str| words.iter().any(|word| word == text);
                text.is_some_and(fits).then(|| value.clone())
            }
            Self::Color | Self::Picture | Self::Component => text.map(|text| json!(text)),
        }
    }

    /// What an input is when nobody says.
    fn empty(&self) -> Json {
        match self {
            Self::Number { .. } => json!(0),
            Self::Numbers => json!([]),
            Self::Toggle => json!(false),
            Self::Color => json!("#000000"),
            Self::Choice(words) => json!(words.first()),
            Self::Text | Self::Picture | Self::Component => json!(""),
        }
    }

    fn described(&self) -> String {
        match self {
            Self::Number { .. } => "a number".to_owned(),
            Self::Numbers => "numbers such as [4, 8, 15]".to_owned(),
            Self::Text => "words".to_owned(),
            Self::Toggle => "true or false".to_owned(),
            Self::Color => "a colour".to_owned(),
            Self::Picture => "a picture in the file".to_owned(),
            Self::Component => "a component".to_owned(),
            Self::Choice(words) => format!("one of {}", words.join(", ")),
        }
    }
}

fn real(text: &str) -> Option<Real> {
    text.parse().ok().and_then(Real::new)
}

fn json_of(input: &Input) -> Json {
    match input {
        Input::Number(number) => number.to_json(),
        Input::Toggle(on) => json!(on),
        Input::Text(text) => json!(&**text),
        Input::Numbers(numbers) => numbers.iter().map(|number| number.to_json()).collect(),
        Input::Var(name) => json!(format!("${name}")),
    }
}

#[cfg(test)]
#[path = "header_tests.rs"]
mod tests;
