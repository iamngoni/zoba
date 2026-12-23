//
//  Zoba
//  read.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Reads a `.pen` file into nodes that all look the way the newest version
//! writes them.

use std::collections::{BTreeSet, HashMap};

use serde_json::Value as Json;
use zoba_file::JsonMap;

use crate::{CantImport, upgrade::upgrade};

/// The deepest nodes may be nested, so no file can exhaust the stack.
const DEEPEST: usize = 180;

/// Where a node is in [`Pen::nodes`].
pub(crate) type At = usize;

/// One node.
#[derive(Clone, Debug, Default)]
pub(crate) struct Node {
    pub id: String,
    /// Its `type`.
    pub kind: String,
    /// Everything else it says about itself.
    pub keys: JsonMap,
    pub children: Vec<At>,
    /// What a `ref` changes about the parts of its component.
    pub changes: Vec<Change>,
    /// What it is in. For what a `ref` puts inside its component, the `ref`.
    pub parent: Option<At>,
}

/// What a `ref` changes about one part.
#[derive(Clone, Debug)]
pub(crate) struct Change {
    /// The way to the part.
    pub path: Vec<String>,
    pub keys: JsonMap,
    /// What goes in the part in place of its own children.
    pub children: Option<Vec<At>>,
    /// The node that takes its place.
    pub instead: Option<At>,
}

/// A page of the file.
#[derive(Clone, Debug)]
pub(crate) struct Page {
    pub id: String,
    pub name: String,
    pub children: Vec<At>,
}

/// A whole file.
#[derive(Debug, Default)]
pub(crate) struct Pen {
    pub nodes: Vec<Node>,
    pub pages: Vec<Page>,
    pub variables: JsonMap,
    pub themes: JsonMap,
    pub imports: JsonMap,
    by_id: HashMap<String, At>,
}

impl Pen {
    pub fn read(bytes: &[u8]) -> Result<Self, CantImport> {
        serde_json::from_slice(bytes)
            .map_err(|_| CantImport::NotPen)
            .and_then(Self::from_json)
    }

    pub fn from_json(json: Json) -> Result<Self, CantImport> {
        let Json::Object(mut file) = json else {
            return Err(CantImport::NotPen);
        };
        let Some(Json::Array(children)) = file.remove("children") else {
            return Err(CantImport::NotPen);
        };
        let mut part = |key: &str| match file.remove(key) {
            Some(Json::Object(map)) => map,
            _ => JsonMap::new(),
        };
        let mut pen = Self {
            variables: part("variables"),
            themes: part("themes"),
            imports: part("imports"),
            ..Self::default()
        };
        // Files from before there were pages hold their nodes directly.
        let mut loose = Vec::new();
        for child in children {
            if child["type"] == "page" {
                pen.page(child);
            } else {
                loose.extend(pen.node(child, None, 0));
            }
        }
        if !loose.is_empty() || pen.pages.is_empty() {
            let page = Page {
                id: "page:1".to_owned(),
                name: "Page 1".to_owned(),
                children: loose,
            };
            pen.pages.insert(0, page);
        }
        Ok(pen)
    }

    fn page(&mut self, page: Json) {
        let Json::Object(mut page) = page else { return };
        let children = nodes_in(page.remove("children"));
        let children = children
            .into_iter()
            .filter_map(|child| self.node(child, None, 0))
            .collect();
        let count = self.pages.len() + 1;
        self.pages.push(Page {
            id: words(page.get("id")).unwrap_or_else(|| format!("page:{count}")),
            name: words(page.get("name")).unwrap_or_else(|| format!("Page {count}")),
            children,
        });
    }

    fn node(&mut self, node: Json, parent: Option<At>, depth: usize) -> Option<At> {
        let Json::Object(mut keys) = node else {
            return None;
        };
        if depth > DEEPEST {
            return None;
        }
        let kind = words(keys.remove("type").as_ref())?;
        let id = words(keys.remove("id").as_ref());
        let children = nodes_in(keys.remove("children"));
        let descendants = match keys.remove("descendants") {
            Some(Json::Object(map)) => map,
            _ => JsonMap::new(),
        };
        let at = self.nodes.len();
        let id = id.unwrap_or_else(|| format!("node:{at}"));
        let (kind, keys) = upgrade(kind, keys);
        self.nodes.push(Node {
            id: id.clone(),
            kind,
            keys,
            parent,
            ..Node::default()
        });
        self.by_id.entry(id).or_insert(at);
        let children = children
            .into_iter()
            .filter_map(|child| self.node(child, Some(at), depth + 1))
            .collect();
        self.nodes[at].children = children;
        let changes = descendants
            .into_iter()
            .filter_map(|(path, change)| self.change(&path, change, at, depth))
            .collect();
        self.nodes[at].changes = changes;
        Some(at)
    }

    fn change(&mut self, path: &str, change: Json, user: At, depth: usize) -> Option<Change> {
        let path: Vec<_> = path.split('/').map(str::to_owned).collect();
        let Json::Object(mut keys) = change else {
            return None;
        };
        if keys.contains_key("type") {
            let instead = self.node(Json::Object(keys), Some(user), depth + 1)?;
            return Some(Change {
                path,
                keys: JsonMap::new(),
                children: None,
                instead: Some(instead),
            });
        }
        let children = keys.remove("children").map(|children| {
            nodes_in(Some(children))
                .into_iter()
                .filter_map(|child| self.node(child, Some(user), depth + 1))
                .collect()
        });
        let (_, keys) = upgrade(String::new(), keys);
        Some(Change {
            path,
            keys,
            children,
            instead: None,
        })
    }

    pub fn find(&self, id: &str) -> Option<At> {
        self.by_id.get(id).copied()
    }

    pub fn get(&self, at: At) -> &Node {
        &self.nodes[at]
    }

    /// The libraries that something in the file uses: the name it has for
    /// each, and where it is.
    pub fn libraries(&self) -> Vec<(String, String)> {
        let mut used = BTreeSet::new();
        for node in &self.nodes {
            let changed = node.changes.iter().map(|change| &change.keys);
            for keys in std::iter::once(&node.keys).chain(changed) {
                used.extend(keys.get("ref").and_then(Json::as_str).and_then(library));
                keys.values().for_each(|json| named(json, &mut used));
            }
        }
        self.variables
            .values()
            .for_each(|json| named(json, &mut used));
        self.imports
            .iter()
            .filter(|(name, _)| used.contains(name.as_str()))
            .filter_map(|(name, path)| Some((name.clone(), path.as_str()?.to_owned())))
            .collect()
    }

    /// Says where files are when they are measured from another folder.
    pub fn moved(&mut self, place: impl Fn(&str) -> String) {
        for node in &mut self.nodes {
            let changed = node.changes.iter_mut().map(|change| &mut change.keys);
            for keys in std::iter::once(&mut node.keys).chain(changed) {
                move_files(keys, &place);
            }
        }
    }
}

fn library(name: &str) -> Option<&str> {
    name.split_once(':').map(|(library, _)| library)
}

/// The libraries whose variables a value follows.
fn named<'j>(json: &'j Json, used: &mut BTreeSet<&'j str>) {
    match json {
        Json::String(text) => used.extend(text.strip_prefix('$').and_then(library)),
        Json::Array(all) => all.iter().for_each(|json| named(json, used)),
        Json::Object(map) => map.values().for_each(|json| named(json, used)),
        _ => {}
    }
}

fn move_files(map: &mut JsonMap, place: &impl Fn(&str) -> String) {
    for (key, json) in map {
        match json {
            Json::String(path) if key == "url" || key == "scriptUri" => *path = place(path),
            Json::Object(map) => move_files(map, place),
            Json::Array(all) => all
                .iter_mut()
                .filter_map(Json::as_object_mut)
                .for_each(|map| move_files(map, place)),
            _ => {}
        }
    }
}

fn nodes_in(json: Option<Json>) -> Vec<Json> {
    match json {
        Some(Json::Array(nodes)) => nodes,
        _ => Vec::new(),
    }
}

fn words(json: Option<&Json>) -> Option<String> {
    json.and_then(Json::as_str)
        .filter(|words| !words.is_empty())
        .map(str::to_owned)
}

#[cfg(test)]
#[path = "read_tests.rs"]
mod tests;
