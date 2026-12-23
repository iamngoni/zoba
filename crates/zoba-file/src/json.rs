//
//  Zoba
//  json.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Small helpers for taking JSON apart, with errors an agent can act on.

use std::{borrow::Cow, fmt};

use serde_json::Value as Json;

/// A JSON object, with its keys in the order they were written.
pub type JsonMap = serde_json::Map<String, Json>;

/// A value that doesn't fit where it was put.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Expected {
    /// Where it was, such as `fill[1].stops`.
    at: String,
    /// What would have fitted.
    wanted: Cow<'static, str>,
    /// What was there.
    got: String,
}

impl std::error::Error for Expected {}

impl Expected {
    /// Says what was wanted, and shows what was there instead.
    #[must_use]
    pub fn new(wanted: impl Into<Cow<'static, str>>, got: &Json) -> Self {
        let mut got = got.to_string();
        if got.chars().count() > 60 {
            got = got.chars().take(57).collect::<String>() + "...";
        }
        Self {
            at: String::new(),
            wanted: wanted.into(),
            got,
        }
    }

    /// Something that had to be there and wasn't.
    #[must_use]
    pub fn missing(wanted: impl Into<Cow<'static, str>>) -> Self {
        Self {
            at: String::new(),
            wanted: wanted.into(),
            got: "nothing".into(),
        }
    }

    /// Adds the key the value was under.
    #[must_use]
    pub fn at(mut self, key: &str) -> Self {
        self.at = if self.at.is_empty() || self.at.starts_with('[') {
            format!("{key}{}", self.at)
        } else {
            format!("{key}.{}", self.at)
        };
        self
    }

    /// Adds the place in a list the value was at.
    #[must_use]
    pub fn item(mut self, index: usize) -> Self {
        self.at = if self.at.is_empty() || self.at.starts_with('[') {
            format!("[{index}]{}", self.at)
        } else {
            format!("[{index}].{}", self.at)
        };
        self
    }
}

impl fmt::Display for Expected {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if !self.at.is_empty() {
            write!(f, "`{}`: ", self.at)?;
        }
        write!(f, "expected {}, got {}", self.wanted, self.got)
    }
}

/// The object inside `json`.
pub fn object<'a>(json: &'a Json, wanted: &'static str) -> Result<&'a JsonMap, Expected> {
    json.as_object().ok_or_else(|| Expected::new(wanted, json))
}

/// The text inside `json`.
pub fn text<'a>(json: &'a Json, wanted: &'static str) -> Result<&'a str, Expected> {
    json.as_str().ok_or_else(|| Expected::new(wanted, json))
}

/// Reads every item of a list.
pub fn list<T>(
    json: &Json,
    wanted: &'static str,
    read: impl Fn(&Json) -> Result<T, Expected>,
) -> Result<Vec<T>, Expected> {
    json.as_array()
        .ok_or_else(|| Expected::new(wanted, json))?
        .iter()
        .enumerate()
        .map(|(index, item)| read(item).map_err(|error| error.item(index)))
        .collect()
}

/// Reads one key of an object, when it is there.
pub fn field<T>(
    map: &JsonMap,
    key: &str,
    read: impl FnOnce(&Json) -> Result<T, Expected>,
) -> Result<Option<T>, Expected> {
    match map.get(key) {
        None | Some(Json::Null) => Ok(None),
        Some(json) => read(json).map(Some).map_err(|error| error.at(key)),
    }
}

/// Refuses keys that `known` doesn't list, so a typing mistake isn't lost.
pub fn only(map: &JsonMap, known: &'static [&'static str]) -> Result<(), Expected> {
    match map.keys().find(|key| !known.contains(&key.as_str())) {
        None => Ok(()),
        Some(key) => Err(Expected::new(
            format!("only {}", known.join(", ")),
            &Json::String(key.clone()),
        )),
    }
}

#[cfg(test)]
#[path = "json_tests.rs"]
mod tests;
