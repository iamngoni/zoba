//
//  Zoba
//  args.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Reads what an agent gives a tool.
//!
//! Agents mix up names and shapes: one layer where a list goes, or `path` for
//! `file`. Whatever can only mean one thing is understood.

use serde_json::Value as Json;
use zoba_file::JsonMap;

/// What was given to a tool, until each part of it is taken.
#[derive(Debug)]
pub(crate) struct Args {
    map: JsonMap,
}

/// Why a tool can't do something, in words for the agent.
pub(crate) type Answer<T> = Result<T, String>;

impl Args {
    pub const fn new(map: JsonMap) -> Self {
        Self { map }
    }

    /// Takes a value by its name, or another name for it.
    pub fn take(&mut self, names: &[&str]) -> Option<Json> {
        let found = names.iter().find_map(|name| self.map.shift_remove(*name));
        found.filter(|value| !value.is_null())
    }

    /// Takes a list or an object. Some programs write those as text.
    pub fn take_whole(&mut self, names: &[&str]) -> Option<Json> {
        let value = self.take(names)?;
        let text = value.as_str().map(str::trim_start);
        let text = text.filter(|text| text.starts_with(['[', '{']));
        let whole = text.and_then(|text| serde_json::from_str(text).ok());
        Some(whole.unwrap_or(value))
    }

    pub fn text(&mut self, names: &[&str]) -> Answer<Option<String>> {
        match self.take(names) {
            None => Ok(None),
            Some(Json::String(text)) => Ok(Some(text)),
            Some(Json::Number(number)) => Ok(Some(number.to_string())),
            Some(other) => Err(format!("`{}` takes text, not {}", names[0], short(&other))),
        }
    }

    pub fn need(&mut self, names: &[&str], what: &str) -> Answer<String> {
        self.text(names)?
            .filter(|text| !text.trim().is_empty())
            .ok_or_else(|| format!("`{}` is missing: {what}", names[0]))
    }

    pub fn flag(&mut self, names: &[&str]) -> Answer<Option<bool>> {
        match self.take(names) {
            None => Ok(None),
            Some(Json::Bool(is_on)) => Ok(Some(is_on)),
            Some(Json::String(text)) if text == "true" => Ok(Some(true)),
            Some(Json::String(text)) if text == "false" => Ok(Some(false)),
            Some(other) => Err(format!(
                "`{}` takes true or false, not {}",
                names[0],
                short(&other)
            )),
        }
    }

    pub fn number(&mut self, names: &[&str]) -> Answer<Option<f64>> {
        let Some(value) = self.take(names) else {
            return Ok(None);
        };
        let number = match &value {
            Json::String(text) => text.trim().parse().ok(),
            other => other.as_f64(),
        };
        number
            .filter(|number: &f64| number.is_finite())
            .map(Some)
            .ok_or_else(|| format!("`{}` takes a number, not {}", names[0], short(&value)))
    }

    /// A whole number that isn't below zero.
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "clamped, and nobody counts that far"
    )]
    pub fn count(&mut self, names: &[&str]) -> Answer<Option<usize>> {
        let number = self.number(names)?;
        Ok(number.map(|number| number.clamp(0.0, 1e9).round() as usize))
    }

    /// Several names or IDs. One alone counts as a list, and so does a layer
    /// that was read earlier.
    pub fn list(&mut self, names: &[&str]) -> Answer<Vec<String>> {
        let one = |value: &Json| match value {
            Json::String(text) => Ok(text.clone()),
            Json::Object(map) => map
                .get("id")
                .and_then(Json::as_str)
                .map(str::to_owned)
                .ok_or_else(|| format!("`{}` takes IDs, paths or names", names[0])),
            other => Err(format!(
                "`{}` takes IDs, paths or names, not {}",
                names[0],
                short(other)
            )),
        };
        match self.take_whole(names) {
            None => Ok(Vec::new()),
            Some(Json::Array(all)) => all.iter().map(one).collect(),
            Some(value) => Ok(vec![one(&value)?]),
        }
    }

    pub fn map(&mut self, names: &[&str]) -> Answer<Option<JsonMap>> {
        match self.take_whole(names) {
            None => Ok(None),
            Some(Json::Object(map)) => Ok(Some(map)),
            Some(other) => Err(format!(
                "`{}` takes an object, not {}",
                names[0],
                short(&other)
            )),
        }
    }

    /// Takes everything that is left.
    pub fn rest(&mut self) -> JsonMap {
        std::mem::take(&mut self.map)
    }

    /// What nobody asked for.
    pub fn left(&self) -> Vec<&str> {
        self.map.keys().map(String::as_str).collect()
    }
}

/// A value as short as it takes to recognise it.
pub(crate) fn short(value: &Json) -> String {
    let text = value.to_string();
    let mut letters = text.chars();
    let start: String = letters.by_ref().take(60).collect();
    if letters.next().is_some() {
        format!("`{start}…`")
    } else {
        format!("`{start}`")
    }
}

#[cfg(test)]
#[path = "args_tests.rs"]
mod tests;
