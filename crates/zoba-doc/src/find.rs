//
//  Zoba
//  find.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Searches a design for layers.

use regex::{Regex, RegexBuilder};
use serde_json::Value as Json;
use zoba_file::{
    AssetId, Expected, Id, JsonMap, Key, Kind, Layer, LayoutMode, Name, Path, Refs, Value,
};

use crate::{
    Document, Draft, EditError, Part, Why, document::words_of, expand::expand, loose,
    names::did_you_mean,
};

/// Words to look for.
#[derive(Clone, Debug)]
pub enum Words {
    /// These, in any case.
    Are(String),
    /// Anything that fits a pattern.
    Fit(Regex),
}

impl Words {
    /// How well some words fit: 0 when they are the same, 1 when only the
    /// case is different, 2 when they hold what was looked for.
    fn rank(&self, words: &str) -> Option<u8> {
        match self {
            Self::Are(wanted) if words == wanted => Some(0),
            Self::Are(wanted) => {
                let (words, wanted) = (words.to_lowercase(), wanted.to_lowercase());
                (words == wanted)
                    .then_some(1)
                    .or_else(|| words.contains(&wanted).then_some(2))
            }
            Self::Fit(pattern) => pattern.is_match(words).then_some(0),
        }
    }

    /// Words, or a pattern written `/like this/i`.
    fn read(json: &Json) -> Result<Self, EditError> {
        let pattern = |source: &str, flags: &str| {
            RegexBuilder::new(source)
                .case_insensitive(flags.contains('i'))
                .multi_line(flags.contains('m'))
                .dot_matches_new_line(flags.contains('s'))
                .build()
                .map(Self::Fit)
                .map_err(|error| {
                    EditError::new(
                        Why::Value,
                        format!("the pattern /{source}/ can't be used: {error}"),
                    )
                })
        };
        match json {
            Json::String(words) => match words
                .strip_prefix('/')
                .and_then(|rest| rest.rsplit_once('/'))
            {
                Some((source, flags))
                    if !source.is_empty() && flags.chars().all(|flag| "gimsuy".contains(flag)) =>
                {
                    pattern(source, flags)
                }
                _ => Ok(Self::Are(words.trim().to_owned())),
            },
            Json::Object(map) if map.contains_key("regex") => {
                let word = |name: &str| map.get(name).and_then(Json::as_str).unwrap_or_default();
                pattern(word("regex"), word("flags"))
            }
            _ => Err(Expected::new("words, or a pattern such as /^Bill/i", json).into()),
        }
    }
}

/// A key and what it is set to, or `None` when it isn't set.
pub type Setting = (Key, Option<Value>);

/// What to look for. A layer has to fit all of it.
#[derive(Clone, Debug, Default)]
pub struct Query {
    /// Its name. The best fits win: the same name, then the same in another
    /// case, then names that hold it.
    pub name: Option<Words>,
    /// Words in it.
    pub text: Option<Words>,
    /// What it is. Any of these will do.
    pub kinds: Vec<Kind>,
    /// Whether it is a component.
    pub component: Option<bool>,
    /// The component it uses.
    pub of: Option<Id>,
    /// A variable it uses.
    pub var: Option<Name>,
    /// A picture, script or shader it uses.
    pub asset: Option<AssetId>,
    /// Keys and what they are set to, for each kind of layer that can fit.
    /// Empty when any will do.
    pub keys: Vec<(Kind, Vec<Setting>)>,
    /// The page or layer to look in. In a use, its parts are searched.
    pub within: Option<Path>,
    /// The most layers to give back.
    pub limit: Option<usize>,
}

/// Sees whether a layer refers to something.
struct Uses<'q> {
    query: &'q Query,
    var: bool,
    asset: bool,
}

impl Refs for Uses<'_> {
    fn var(&mut self, name: &Name) -> Option<Name> {
        self.var |= self.query.var.as_ref() == Some(name);
        None
    }

    fn asset(&mut self, id: &AssetId) -> Option<AssetId> {
        self.asset |= self.query.asset.as_ref() == Some(id);
        None
    }
}

impl Query {
    /// How well a layer fits, or `None` when it doesn't.
    fn rank(
        &self,
        doc: &Document,
        layer: &Layer,
        is_use: bool,
        users: Option<&[Id]>,
    ) -> Option<u8> {
        let kind = if is_use { &Kind::Use } else { &layer.kind };
        if !self.kinds.is_empty() && !self.kinds.contains(kind) {
            return None;
        }
        if self
            .component
            .is_some_and(|wanted| wanted != crate::draft::is_component_or_set(layer))
        {
            return None;
        }
        if users.is_some_and(|users| !users.contains(&layer.id)) {
            return None;
        }
        if !self.keys.is_empty() {
            let (_, keys) = self.keys.iter().find(|(known, _)| known == kind)?;
            if keys
                .iter()
                .any(|(key, value)| layer.get(*key) != value.as_ref())
            {
                return None;
            }
        }
        if self.var.is_some() || self.asset.is_some() {
            let mut uses = Uses {
                query: self,
                var: self.var.is_none(),
                asset: self.asset.is_none(),
            };
            layer.map_refs(&mut uses);
            if !(uses.var && uses.asset) {
                return None;
            }
        }
        if let Some(wanted) = &self.text {
            wanted.rank(&words_of(layer)?)?;
        }
        match &self.name {
            None => Some(0),
            Some(wanted) => wanted.rank(&doc.title(layer)?),
        }
    }
}

impl Document {
    /// The layers that fit a query, in drawing order. Only those that fit its
    /// name best are given.
    #[must_use]
    pub fn search(&self, query: &Query) -> Vec<Path> {
        let users = query.of.map(|component| self.uses_of(component));
        let users = users.as_deref();
        let mut found: Vec<(u8, Path)> = Vec::new();
        let holder = query
            .within
            .as_ref()
            .filter(|within| self.page(within.first()).is_none());
        let is_use = |id: Id| self.layer(id).is_some_and(|layer| layer.kind == Kind::Use);
        if let Some(within) = holder.filter(|within| within.as_id().is_none_or(is_use)) {
            let whole = expand(self, within.first());
            if let Some(part) = whole.as_ref().and_then(|whole| whole.find(within)) {
                part.walk(&mut |part: &Part<'_>| {
                    if part.path != *within
                        && let Some(rank) = query.rank(self, &part.layer, part.of.is_some(), users)
                    {
                        found.push((rank, part.path.clone()));
                    }
                });
            }
        } else {
            let mut look = |layer: &std::sync::Arc<Layer>, _| {
                if let Some(rank) = query.rank(self, layer, false, users) {
                    found.push((rank, layer.id.into()));
                }
                true
            };
            match &query.within {
                Some(within) => self.walk(within, &mut look),
                None => {
                    for page in self.pages() {
                        self.walk(&page.id.into(), &mut look);
                    }
                }
            }
        }
        let best = found.iter().map(|(rank, _)| *rank).min();
        found
            .into_iter()
            .filter(|(rank, _)| Some(*rank) == best)
            .map(|(_, path)| path)
            .take(query.limit.unwrap_or(usize::MAX))
            .collect()
    }
}

impl Draft {
    /// Reads a query the way an agent writes one: a name, or an object such as
    /// `{"type": "text", "fill": "$accent", "in": "Bills"}`.
    ///
    /// # Errors
    ///
    /// Says which part of it can't be understood.
    pub fn query(&mut self, json: &Json) -> Result<Query, EditError> {
        let map = match json {
            Json::Object(map) if !map.contains_key("regex") => map,
            _ => {
                return Ok(Query {
                    name: Some(Words::read(json)?),
                    ..Query::default()
                });
            }
        };
        let mut query = Query::default();
        let mut keys = JsonMap::new();
        for (name, json) in map {
            match name.as_str() {
                "name" => query.name = Some(Words::read(json).map_err(|error| error.on("`name`"))?),
                "text" | "content" | "contains" => {
                    query.text = Some(Words::read(json).map_err(|error| error.on("`text`"))?);
                }
                "type" | "kind" => query.kinds = kinds(json)?,
                "component" | "reusable" => {
                    query.component = Some(
                        json.as_bool()
                            .ok_or_else(|| Expected::new("true or false", json).at(name))?,
                    );
                }
                "of" | "uses" => {
                    let wanted = json
                        .as_str()
                        .ok_or_else(|| Expected::new("a component's name or ID", json).at(name))?;
                    query.of = Some(self.component_named(wanted)?.0.id);
                }
                "var" | "variable" => {
                    let wanted = json
                        .as_str()
                        .ok_or_else(|| Expected::new("a variable's name", json).at(name))?;
                    query.var = Some(wanted.trim_start_matches('$').into());
                }
                "asset" => {
                    let wanted = json
                        .as_str()
                        .and_then(|id| id.parse().ok())
                        .ok_or_else(|| Expected::new("an asset's ID", json).at(name))?;
                    query.asset = Some(wanted);
                }
                "in" | "within" | "page" | "parent" | "inside" => {
                    let wanted = json.as_str().ok_or_else(|| {
                        Expected::new("a page or layer, by name or ID", json).at(name)
                    })?;
                    query.within = Some(self.find(wanted)?);
                }
                "limit" => {
                    query.limit = Some(
                        json.as_u64()
                            .and_then(|limit| usize::try_from(limit).ok())
                            .ok_or_else(|| Expected::new("a whole number", json).at(name))?,
                    );
                }
                "id" => {
                    return Err(EditError::new(
                        Why::Value,
                        "to get a layer by its ID, use the ID itself, as in `get(\"k3Pw9xQa\")`",
                    ));
                }
                _ => {
                    keys.insert(name.clone(), json.clone());
                }
            }
        }
        if keys.is_empty() {
            return Ok(query);
        }
        // The same name can mean different things on different kinds.
        let mut wrong = None;
        let kinds = if query.kinds.is_empty() {
            Kind::ALL
        } else {
            &query.kinds
        };
        for kind in kinds {
            match keys_on(kind, &keys) {
                Ok(Some(read)) => query.keys.push((kind.clone(), read)),
                Ok(None) => {}
                Err(error) => wrong = wrong.or(Some(error)),
            }
        }
        if query.keys.is_empty() {
            return Err(wrong.unwrap_or_else(|| {
                let known =
                    |name: &str| name.parse::<Key>().is_ok() || zoba_file::alias(name).is_some();
                let name = keys
                    .keys()
                    .find(|name| !known(name))
                    .or_else(|| keys.keys().next())
                    .map_or("", String::as_str);
                let names = Key::ALL.iter().map(|key| key.name()).chain([
                    "type",
                    "text",
                    "of",
                    "var",
                    "asset",
                    "component",
                    "in",
                    "limit",
                ]);
                EditError::new(
                    Why::Value,
                    format!(
                        "`{name}` isn't something to look for{}",
                        did_you_mean(name, names)
                    ),
                )
            }));
        }
        Ok(query)
    }

    /// The layers that fit a query.
    ///
    /// # Errors
    ///
    /// As [`Self::query`].
    pub fn find_all(&mut self, json: &Json) -> Result<Vec<Path>, EditError> {
        let query = self.query(json)?;
        Ok(self.doc().search(&query))
    }
}

/// What some keys mean on one kind of layer. `None` when it can't have them.
fn keys_on(kind: &Kind, keys: &JsonMap) -> Result<Option<Vec<Setting>>, EditError> {
    let mut all = Vec::new();
    for (name, json) in keys {
        let one = JsonMap::from_iter([(name.clone(), json.clone())]);
        let inside = loose::Setting {
            inside: LayoutMode::Free,
            now: None,
            letters: None,
        };
        let read = loose::read(&one, kind, inside, &mut Vec::new())?.keys;
        if read.is_empty() {
            return Ok(None);
        }
        for (key, json) in read {
            all.push((key, json.map(|json| key.read(&json)).transpose()?));
        }
    }
    Ok(Some(all))
}

/// One kind of layer, or several.
fn kinds(json: &Json) -> Result<Vec<Kind>, EditError> {
    let read = |json: &Json| {
        let word = json
            .as_str()
            .ok_or_else(|| Expected::new("a type of layer, such as \"text\"", json).at("type"))?;
        loose::kind_named(word)
            .map(|(kind, _)| kind)
            .ok_or_else(|| {
                EditError::new(
                    Why::Value,
                    format!(
                        "there is no type `{word}`{}",
                        did_you_mean(word, Kind::ALL.iter().map(Kind::name))
                    ),
                )
            })
    };
    match json {
        Json::Array(all) => all.iter().map(read).collect(),
        _ => Ok(vec![read(json)?]),
    }
}

#[cfg(test)]
#[path = "find_tests.rs"]
mod tests;
