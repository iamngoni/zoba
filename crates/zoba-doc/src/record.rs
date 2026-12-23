//
//  Zoba
//  record.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Writes changes down so they can be made again.
//!
//! A record says how everything a change touched is afterwards, in the lines a
//! file would have for it. Making the changes of a log one after another, from
//! the version they started at, gives every version in between.

use std::{collections::BTreeMap, fmt, sync::Arc};

use serde_json::{Value as Json, json};
use zoba_file::{Asset, AssetId, Comment, Expected, Id, JsonMap, Layer, Line, Path, Var};

use crate::{Change, Delta, Document};

impl Delta {
    /// The change, written down. `keep` can put an asset's content somewhere
    /// else, and gives what to write in its place.
    #[must_use]
    pub fn record(&self, mut keep: impl FnMut(&Asset) -> Asset) -> JsonMap {
        let mut record = JsonMap::new();
        if let Some((_, header)) = &self.header {
            put_list(&mut record, "header", [Line::Header(header.clone())]);
        }
        // A list is written whole, because its order can change too. One that
        // is empty now has to say so.
        if let Some((_, all)) = &self.libraries {
            let all = all.iter().cloned().map(Line::Library);
            put_list(&mut record, "libraries", all);
        }
        if let Some((_, all)) = &self.axes {
            put_list(&mut record, "axes", all.iter().cloned().map(Line::Axis));
        }
        if let Some((_, all)) = &self.vars {
            let all = all.iter().map(|var| Line::Var(Var::clone(var)));
            put_list(&mut record, "vars", all);
        }
        if let Some((_, all)) = &self.pages {
            put_list(&mut record, "pages", all.iter().cloned().map(Line::Page));
        }
        put_changes(&mut record, "layers", &self.layers, |layer| {
            Line::Layer(Layer::clone(layer))
        });
        put_changes(&mut record, "comments", &self.comments, |comment| {
            Line::Comment(Comment::clone(comment))
        });
        put_changes(&mut record, "assets", &self.assets, |asset| {
            Line::Asset(keep(asset))
        });
        if !self.children.is_empty() {
            let order = self.children.iter().map(|(parent, change)| {
                let ids = change.after.as_deref().unwrap_or_default();
                let ids = ids.iter().map(|id| json!(id.to_string())).collect();
                (parent.to_string(), Json::Array(ids))
            });
            record.insert("order".to_owned(), Json::Object(order.collect()));
        }
        if let Some((_, all)) = &self.unknown {
            let all = all.iter().cloned().map(Json::Object).collect();
            record.insert("unknown".to_owned(), all);
        }
        record
    }
}

/// What the key is called that lists things which aren't there any more.
fn gone(key: &str) -> String {
    format!("gone {key}")
}

fn put_list(record: &mut JsonMap, key: &str, lines: impl IntoIterator<Item = Line>) {
    let lines = lines.into_iter().map(|line| Json::Object(line.to_json()));
    record.insert(key.to_owned(), lines.collect());
}

/// Writes down what is new or different, and what is gone.
fn put_changes<K: fmt::Display, V>(
    record: &mut JsonMap,
    key: &str,
    changes: &BTreeMap<K, Change<Arc<V>>>,
    line: impl FnMut(&Arc<V>) -> Line,
) {
    let new: Vec<Line> = changes
        .values()
        .filter_map(|change| change.after.as_ref())
        .map(line)
        .collect();
    if !new.is_empty() {
        put_list(record, key, new);
    }
    let old: Vec<Json> = changes
        .iter()
        .filter(|(_, change)| change.after.is_none())
        .map(|(id, _)| json!(id.to_string()))
        .collect();
    if !old.is_empty() {
        record.insert(gone(key), Json::Array(old));
    }
}

impl Document {
    /// Makes a change again that was written down for exactly this version.
    /// `restore` gets back what was put somewhere else.
    ///
    /// # Errors
    ///
    /// When the record is damaged, or was for another version.
    pub fn replay(
        &self,
        record: &JsonMap,
        mut restore: impl FnMut(Asset) -> Asset,
    ) -> Result<Self, Expected> {
        let mut new = self.clone();
        for id in ids::<Id>(record, &gone("layers"))? {
            new.layers.remove(&id);
        }
        for line in lines(record, "header")? {
            if let Line::Header(header) = line {
                new.header = header;
            }
        }
        if let Some(all) = list(record, "libraries", |line| match line {
            Line::Library(library) => Some(library),
            _ => None,
        })? {
            new.libraries = all.into();
        }
        if let Some(all) = list(record, "axes", |line| match line {
            Line::Axis(axis) => Some(axis),
            _ => None,
        })? {
            new.axes = all.into();
        }
        if let Some(all) = list(record, "vars", |line| match line {
            Line::Var(var) => Some(Arc::new(var)),
            _ => None,
        })? {
            new.vars = all.into();
        }
        if let Some(all) = list(record, "pages", |line| match line {
            Line::Page(page) => Some(page),
            _ => None,
        })? {
            new.pages = all.into();
        }
        for line in lines(record, "layers")? {
            if let Line::Layer(layer) = line {
                new.put(layer);
            }
        }
        for line in lines(record, "comments")? {
            if let Line::Comment(comment) = line {
                new.comments.insert(comment.id, comment.into());
            }
        }
        for id in ids::<Id>(record, &gone("comments"))? {
            new.comments.remove(&id);
        }
        for line in lines(record, "assets")? {
            if let Line::Asset(asset) = line {
                let asset = restore(asset);
                new.assets.insert(asset.id.clone(), asset.into());
            }
        }
        for id in ids::<AssetId>(record, &gone("assets"))? {
            new.assets.remove(&id);
        }
        if let Some(order) = record.get("order") {
            let order = order
                .as_object()
                .ok_or_else(|| Expected::new("lists of IDs", order).at("order"))?;
            for (parent, list) in order {
                let path: Path = parent
                    .parse()
                    .map_err(|_| Expected::new("the way to a layer", &json!(parent)).at("order"))?;
                new.list(&path, ids_in(list)?);
            }
        }
        if let Some(all) = record.get("unknown").and_then(Json::as_array) {
            // A later version may know them, and still has to leave them as
            // they were here.
            let all = all.iter().filter_map(Json::as_object).cloned();
            new.unknown = all.collect::<Vec<JsonMap>>().into();
        }
        Ok(new)
    }
}

fn lines(record: &JsonMap, key: &str) -> Result<Vec<Line>, Expected> {
    let Some(json) = record.get(key) else {
        return Ok(Vec::new());
    };
    let wrong = |json: &Json| Expected::new("lines of a file", json).at(key);
    let all = json.as_array().ok_or_else(|| wrong(json))?;
    all.iter()
        .map(|json| {
            let map = json.as_object().ok_or_else(|| wrong(json))?;
            Line::from_json(map.clone(), |_| {}).map_err(|error| error.at(key))
        })
        .collect()
}

/// A whole list, when the record has one.
fn list<T>(
    record: &JsonMap,
    key: &str,
    take: impl Fn(Line) -> Option<T>,
) -> Result<Option<Vec<T>>, Expected> {
    if !record.contains_key(key) {
        return Ok(None);
    }
    Ok(Some(
        lines(record, key)?.into_iter().filter_map(take).collect(),
    ))
}

fn ids<T: std::str::FromStr>(record: &JsonMap, key: &str) -> Result<Vec<T>, Expected> {
    record.get(key).map_or_else(
        || Ok(Vec::new()),
        |json| ids_in(json).map_err(|error| error.at(key)),
    )
}

fn ids_in<T: std::str::FromStr>(json: &Json) -> Result<Vec<T>, Expected> {
    let wrong = |json: &Json| Expected::new("an ID", json);
    let all = json.as_array().ok_or_else(|| wrong(json))?;
    all.iter()
        .map(|json| {
            json.as_str()
                .and_then(|id| id.parse().ok())
                .ok_or_else(|| wrong(json))
        })
        .collect()
}

#[cfg(test)]
#[path = "record_tests.rs"]
mod tests;
