//
//  Zoba
//  text.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! The words in a text layer and how parts of them can differ.

use std::sync::Arc;

use serde_json::{Value as Json, json};

use crate::{
    Expected, Key, Name, Props,
    json::{object, text},
    value::words,
};

words! {
    /// Which side lines of text start from.
    TextAlign {
        /// The left.
        Left = "left" | "start",
        /// The middle.
        Center = "center",
        /// The right.
        Right = "right" | "end",
        /// Both sides, stretching the spaces.
        Justify = "justify",
    }
}

words! {
    /// Where text sits in a box taller than it.
    VAlign {
        /// At the top.
        Top = "top" | "start",
        /// In the middle.
        Middle = "middle" | "center",
        /// At the bottom.
        Bottom = "bottom" | "end",
    }
}

words! {
    /// A change of letter case that leaves the words themselves alone.
    Case {
        /// ALL CAPITALS.
        Upper = "upper" | "uppercase",
        /// all small letters.
        Lower = "lower" | "lowercase",
        /// The First Letter Of Each Word.
        Title = "title" | "capitalize",
    }
}

/// The words themselves, or the variable that supplies them.
///
/// Plain text is always literal, so `$450.00` is a price and never a variable.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum TextValue {
    /// These words.
    Is(Arc<str>),
    /// The words of a variable, written `{"var":"greeting"}`.
    Var(Name),
}

impl TextValue {
    pub(crate) fn from_json(json: &Json) -> Result<Self, Expected> {
        const WANTED: &str = "text, or {\"var\":\"name\"}";
        match json {
            Json::String(words) => Ok(Self::Is(words.as_str().into())),
            // A number is what people mean by the text "42".
            Json::Number(number) => Ok(Self::Is(number.to_string().into())),
            Json::Object(map) if map.len() == 1 => match map.get("var").and_then(Json::as_str) {
                Some(name) if !name.is_empty() => {
                    Ok(Self::Var(name.trim_start_matches('$').into()))
                }
                _ => Err(Expected::new(WANTED, json)),
            },
            _ => Err(Expected::new(WANTED, json)),
        }
    }

    pub(crate) fn to_json(&self) -> Json {
        match self {
            Self::Is(words) => json!(**words),
            Self::Var(name) => json!({"var": **name}),
        }
    }
}

impl From<&str> for TextValue {
    fn from(words: &str) -> Self {
        Self::Is(words.into())
    }
}

/// A stretch of text with its own style.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Run {
    /// The words.
    pub text: Arc<str>,
    /// What differs from the rest of the layer.
    pub style: Props,
}

impl Run {
    /// The keys one stretch of text can change.
    pub const KEYS: &[Key] = &[
        Key::Font,
        Key::FontSize,
        Key::Weight,
        Key::Italic,
        Key::LineHeight,
        Key::Tracking,
        Key::Raise,
        Key::Underline,
        Key::Strike,
        Key::Link,
        Key::Case,
        Key::Features,
        Key::Axes,
        Key::Fill,
    ];

    pub(crate) fn from_json(json: &Json) -> Result<Self, Expected> {
        let map = object(json, "a run such as {\"text\":\"Friday\",\"weight\":700}")?;
        let words = map.get("text").ok_or_else(|| Expected::missing("`text`"))?;
        let words = text(words, "text").map_err(|error| error.at("text"))?;
        let mut rest = map.clone();
        rest.shift_remove("text");
        let style = Props::from_json(&rest)?;
        if let Some((key, _)) = style.iter().find(|(key, _)| !Self::KEYS.contains(key)) {
            return Err(Expected::new(
                "a key text can change part way, such as weight or fill",
                &json!(key.name()),
            ));
        }
        Ok(Self {
            text: words.into(),
            style,
        })
    }

    pub(crate) fn to_json(&self) -> Json {
        let mut map = serde_json::Map::new();
        map.insert("text".into(), json!(*self.text));
        map.extend(self.style.to_json());
        Json::Object(map)
    }
}

#[cfg(test)]
#[path = "text_tests.rs"]
mod tests;
