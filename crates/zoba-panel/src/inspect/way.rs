//
//  Zoba
//  way.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! The way to what a field is for: a key of a layer, or something inside what
//! the key holds, such as the blur of the second effect.

use std::sync::Arc;

use serde_json::{Value as Json, json};
use zoba_file::{JsonMap, Key, Name, Refs, is_amount};

/// One step further in.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Step {
    /// One of a list.
    Item(usize),
    /// What has a name.
    Named(Arc<str>),
}

/// The way to something in a layer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Way {
    pub key: Key,
    steps: Vec<Step>,
}

/// Notes whether something follows a variable.
struct Seen(bool);

impl Refs for Seen {
    fn var(&mut self, _: &Name) -> Option<Name> {
        self.0 = true;
        None
    }
}

/// Whether a key holds words that always mean themselves, whatever they start
/// with.
const fn is_literal(key: Key) -> bool {
    matches!(
        key,
        Key::Name | Key::Data | Key::Link | Key::Url | Key::About | Key::Of | Key::Pen
    )
}

impl From<Key> for Way {
    fn from(key: Key) -> Self {
        Self {
            key,
            steps: Vec::new(),
        }
    }
}

impl From<&Self> for Way {
    fn from(way: &Self) -> Self {
        way.clone()
    }
}

impl Way {
    /// One of the list this leads to.
    pub fn item(&self, at: usize) -> Self {
        self.and(Step::Item(at))
    }

    /// Something with a name in what this leads to.
    pub fn named(&self, name: impl Into<Arc<str>>) -> Self {
        self.and(Step::Named(name.into()))
    }

    fn and(&self, step: Step) -> Self {
        let mut way = self.clone();
        way.steps.push(step);
        way
    }

    /// Whether this is the key itself.
    pub const fn is_key(&self) -> bool {
        self.steps.is_empty()
    }

    /// A name for the field that stays the same.
    pub fn id(&self) -> Arc<str> {
        let mut id = self.key.name().to_owned();
        for step in &self.steps {
            id.push('.');
            match step {
                Step::Item(at) => id.push_str(&at.to_string()),
                Step::Named(name) => id.push_str(name),
            }
        }
        id.into()
    }

    /// What is there, in the key's value the way [`whole`] writes it.
    pub fn get<'a>(&self, value: &'a Json) -> Option<&'a Json> {
        let found = self.steps.iter().try_fold(value, |value, step| match step {
            Step::Item(at) => value.get(at),
            Step::Named(name) => value.get(&**name),
        });
        found.filter(|value| !value.is_null())
    }

    /// The variable something that is there follows. The words of a text can
    /// start with a `$` of their own.
    pub fn follows(&self, value: &Json) -> Option<Name> {
        let name = match value {
            _ if is_literal(self.key) => return None,
            Json::String(words) if self.is_input() && is_amount(words) => return None,
            Json::String(words) if self.key != Key::Text => words.strip_prefix('$')?,
            Json::Object(map) if map.len() == 1 => map.get("var")?.as_str()?,
            _ => return None,
        };
        (!name.is_empty()).then(|| name.into())
    }

    /// Whether it is something a script or shader is given.
    fn is_input(&self) -> bool {
        let named = |step: &Step| matches!(step, Step::Named(name) if &**name == "inputs");
        self.key == Key::Inputs || self.steps.iter().any(named)
    }

    /// Whether what is there can follow a variable, `value` being what the key
    /// holds.
    pub fn can_follow(&self, value: Json) -> bool {
        let own = self.put(value, self.follow("a"));
        let mut seen = Seen(false);
        if let Ok(own) = self.key.read(&own) {
            own.map_refs(&mut seen);
        }
        seen.0
    }

    /// What makes it follow a variable.
    pub fn follow(&self, name: &str) -> Json {
        if self.key == Key::Text {
            json!({"var": name})
        } else {
            json!(format!("${name}"))
        }
    }

    /// Words that mean themselves, also where a `$` in front would make them a
    /// variable.
    pub fn say(&self, words: &str) -> Json {
        if self.is_input() && words.starts_with('$') && !is_amount(words) {
            json!({"text": words})
        } else {
            json!(words)
        }
    }

    /// The key's value with something else there. `null` takes it out.
    pub fn put(&self, value: Json, new: Json) -> Json {
        put(value, &self.steps, new)
    }
}

fn put(value: Json, steps: &[Step], new: Json) -> Json {
    let Some((step, rest)) = steps.split_first() else {
        return new;
    };
    match step {
        Step::Item(at) => {
            let Json::Array(mut all) = value else {
                return value;
            };
            if *at >= all.len() {
                return Json::Array(all);
            }
            let own = put(all[*at].take(), rest, new);
            if own.is_null() {
                all.remove(*at);
            } else {
                all[*at] = own;
            }
            Json::Array(all)
        }
        Step::Named(name) => {
            let mut map = match value {
                Json::Object(map) => map,
                _ => JsonMap::new(),
            };
            let own = map.get_mut(&**name).map_or(Json::Null, Json::take);
            let own = put(own, rest, new);
            if own.is_null() {
                map.shift_remove(&**name);
            } else {
                map.insert(name.to_string(), own);
            }
            Json::Object(map)
        }
    }
}

/// Several of something, whether the file has a list or only one.
fn listed(value: Json) -> Vec<Json> {
    match value {
        Json::Array(all) => all,
        Json::Null => Vec::new(),
        own => vec![own],
    }
}

/// A paint with its kind, also when it is only a colour.
fn paint(value: Json) -> Json {
    if value.is_object() {
        value
    } else {
        json!({"paint": "solid", "color": value})
    }
}

fn border(value: Json) -> Json {
    let mut map = match value {
        Json::Object(map) => map,
        // A colour by itself is a border one unit wide.
        own => JsonMap::from_iter([("paint".to_owned(), own)]),
    };
    let own = map.get_mut("paint").map_or(Json::Null, Json::take);
    let paints: Json = listed(own).into_iter().map(paint).collect();
    map.insert("paint".into(), paints);
    map.entry("width").or_insert(json!(1));
    Json::Object(map)
}

/// A key's value in full: a list where there can be one, and a paint with its
/// kind. The file keeps the short way of saying the same.
pub(super) fn whole(key: Key, value: Json) -> Json {
    match key {
        Key::Fill => listed(value).into_iter().map(paint).collect(),
        Key::Stroke => listed(value).into_iter().map(border).collect(),
        Key::Effects => Json::Array(listed(value)),
        // Columns, and then rows.
        Key::Span => match value {
            Json::Array(_) => value,
            Json::Null => json!([1, 1]),
            own => json!([own, 1]),
        },
        _ => value,
    }
}

#[cfg(test)]
#[path = "way_tests.rs"]
mod tests;
