//
//  Zoba
//  var.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Variables, and the axes such as light and dark that change them.

use std::sync::Arc;

use serde_json::{Value as Json, json};

use crate::{
    Bind, Color, Expected, JsonMap, Name, Real, TextValue, Theme,
    json::{list, object, text},
};

/// A choice a design can be shown in, such as `mode` with `light` and `dark`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Axis {
    /// Its name.
    pub name: Name,
    /// Its values. The first is the one used when nothing says otherwise.
    pub values: Vec<Name>,
    /// Keys this version doesn't know.
    pub extra: Option<Arc<JsonMap>>,
}

impl Axis {
    pub(crate) fn from_json(map: &JsonMap) -> Result<Self, Expected> {
        let values = map
            .get("values")
            .ok_or_else(|| Expected::missing("a list of words").at("values"))?;
        let values = list(values, "a list of words", |json| {
            text(json, "a word").map(Name::from)
        })
        .map_err(|error| error.at("values"))?;
        if values.is_empty() {
            return Err(Expected::missing("at least one word").at("values"));
        }
        Ok(Self {
            name: name(map, "axis")?,
            values,
            extra: crate::file::extra(map, &["axis", "values"]),
        })
    }

    pub(crate) fn to_json(&self) -> JsonMap {
        let mut map = JsonMap::new();
        map.insert("axis".into(), json!(*self.name));
        map.insert(
            "values".into(),
            self.values.iter().map(|value| json!(**value)).collect(),
        );
        crate::file::put_extra(&mut map, self.extra.as_ref());
        map
    }
}

/// What a variable holds. It may follow another variable.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum VarValue {
    /// A colour.
    Color(Bind<Color>),
    /// A number.
    Number(Bind<Real>),
    /// Words, such as a font's name.
    Text(TextValue),
    /// On or off.
    Toggle(Bind<bool>),
}

impl VarValue {
    /// The names of the types, in the order menus show them.
    pub const TYPES: &[&str] = &["color", "number", "text", "toggle"];

    /// The type's name in the file.
    #[must_use]
    pub const fn type_name(&self) -> &'static str {
        match self {
            Self::Color(_) => "color",
            Self::Number(_) => "number",
            Self::Text(_) => "text",
            Self::Toggle(_) => "toggle",
        }
    }

    /// Reads a value of the named type.
    ///
    /// # Errors
    ///
    /// Says which types there are, or what this one takes.
    pub fn read(type_name: &str, json: &Json) -> Result<Self, Expected> {
        match type_name {
            "color" | "colour" => Bind::color(json).map(Self::Color),
            "number" => Bind::<Real>::length(json).map(Self::Number),
            "text" | "string" => TextValue::from_json(json).map(Self::Text),
            "toggle" | "boolean" | "bool" => Bind::toggle(json).map(Self::Toggle),
            _ => Err(Expected::new("color, number, text or toggle", &json!(type_name)).at("type")),
        }
    }

    /// The value as the file writes it.
    #[must_use]
    pub fn to_json(&self) -> Json {
        match self {
            Self::Color(value) => value.to_json(),
            Self::Number(value) => value.to_json(),
            Self::Text(value) => value.to_json(),
            Self::Toggle(value) => value.to_json(),
        }
    }

    /// The variable this one follows, if it does.
    #[must_use]
    pub fn follows(&self) -> Option<&Name> {
        match self {
            Self::Color(value) => value.variable(),
            Self::Number(value) => value.variable(),
            Self::Toggle(value) => value.variable(),
            Self::Text(TextValue::Var(name)) => Some(name),
            Self::Text(TextValue::Is(_)) => None,
        }
    }
}

/// A named value a design uses in many places.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Var {
    /// Its name, without the `$`.
    pub name: Name,
    /// Its value when none of `when` applies.
    pub value: VarValue,
    /// Its values for other themes. The last one that applies wins.
    pub when: Vec<(Theme, VarValue)>,
    /// What it is for.
    pub about: Option<Arc<str>>,
    /// Keys this version doesn't know.
    pub extra: Option<Arc<JsonMap>>,
}

impl Var {
    /// A variable with one value.
    #[must_use]
    pub fn new(name: &str, value: VarValue) -> Self {
        Self {
            name: name.into(),
            value,
            when: Vec::new(),
            about: None,
            extra: None,
        }
    }

    /// Reads a variable's line.
    ///
    /// # Errors
    ///
    /// Says what is missing or doesn't fit its type.
    pub fn from_json(map: &JsonMap) -> Result<Self, Expected> {
        let name = name(map, "var")?;
        let kind = map
            .get("type")
            .ok_or_else(|| Expected::missing("color, number, text or toggle").at("type"))?;
        let kind = text(kind, "color, number, text or toggle").map_err(|error| error.at("type"))?;
        let value = map
            .get("value")
            .ok_or_else(|| Expected::missing("a value").at("value"))?;
        let when = match map.get("when") {
            None => Vec::new(),
            Some(json) => list(
                json,
                "a list such as [{\"mode\":\"dark\",\"value\":\"#17231F\"}]",
                |json| {
                    let entry = object(
                        json,
                        "an object such as {\"mode\":\"dark\",\"value\":\"#17231F\"}",
                    )?;
                    let value = entry
                        .get("value")
                        .ok_or_else(|| Expected::missing("a value").at("value"))?;
                    let mut axes = entry.clone();
                    axes.shift_remove("value");
                    Ok((
                        Theme::from_json(&Json::Object(axes))?,
                        VarValue::read(kind, value).map_err(|error| error.at("value"))?,
                    ))
                },
            )
            .map_err(|error| error.at("when"))?,
        };
        Ok(Self {
            name,
            value: VarValue::read(kind, value).map_err(|error| error.at("value"))?,
            when,
            about: map
                .get("about")
                .and_then(Json::as_str)
                .filter(|about| !about.is_empty())
                .map(Into::into),
            extra: crate::file::extra(map, &["var", "type", "value", "when", "about"]),
        })
    }

    /// The variable's line.
    #[must_use]
    pub fn to_json(&self) -> JsonMap {
        let mut map = JsonMap::new();
        map.insert("var".into(), json!(*self.name));
        map.insert("type".into(), json!(self.value.type_name()));
        map.insert("value".into(), self.value.to_json());
        if !self.when.is_empty() {
            let entry = |(theme, value): &(Theme, VarValue)| {
                let mut entry = theme.to_json();
                entry["value"] = value.to_json();
                entry
            };
            map.insert("when".into(), self.when.iter().map(entry).collect());
        }
        if let Some(about) = &self.about {
            map.insert("about".into(), json!(**about));
        }
        crate::file::put_extra(&mut map, self.extra.as_ref());
        map
    }

    /// The value for a theme.
    #[must_use]
    pub fn value_in(&self, theme: &Theme) -> &VarValue {
        self.entry_in(theme).map_or(&self.value, |(_, value)| value)
    }

    /// What says its value for a theme: one of `when`, unless that is its
    /// usual value.
    #[must_use]
    pub fn entry_in(&self, theme: &Theme) -> Option<&(Theme, VarValue)> {
        let mut last = self.when.iter().rev();
        last.find(|(when, _)| when.holds_in(theme))
    }
}

/// A name under `key`, without the `$` people sometimes add.
fn name(map: &JsonMap, key: &'static str) -> Result<Name, Expected> {
    let json = &map[key];
    match json
        .as_str()
        .map(|name| name.trim().trim_start_matches('$'))
    {
        Some(name) if !name.is_empty() => Ok(name.into()),
        _ => Err(Expected::new("a name", json).at(key)),
    }
}

#[cfg(test)]
#[path = "var_tests.rs"]
mod tests;
