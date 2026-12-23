//
//  Zoba
//  world.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! The design being brought in and the libraries it uses, and what each node
//! is once its component is taken into account.

use serde_json::Value as Json;
use zoba_file::JsonMap;

use crate::{
    Fetch, Report,
    ids::Ids,
    read::{At, Change, Node, Pen},
};

/// The deepest components may use each other.
const DEEPEST: usize = 48;

/// A node of one of the files.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Spot {
    pub file: usize,
    pub at: At,
}

/// One of the files.
#[derive(Debug)]
pub(crate) struct Source {
    /// Where it is, from the folder of the design being brought in. Empty for
    /// that design.
    pub from: String,
    pub pen: Pen,
    pub ids: Ids,
    /// The other files it uses.
    pub libraries: Vec<Link>,
}

/// A library that a file uses.
#[derive(Debug)]
pub(crate) struct Link {
    /// What the file calls it.
    pub name: String,
    /// Where it is, from the file.
    pub path: String,
    /// Which of the files it is.
    pub file: usize,
}

/// A node, with what is said about it elsewhere.
#[derive(Clone, Debug)]
pub(crate) struct Raw {
    /// The file whose names its values use.
    pub file: usize,
    pub kind: String,
    pub keys: JsonMap,
    pub children: Vec<Spot>,
    /// Whether what it is in arranges its children.
    pub in_layout: bool,
}

impl Raw {
    pub fn text(&self, key: &str) -> Option<&str> {
        self.keys.get(key).and_then(Json::as_str)
    }

    /// Whether it arranges its children.
    pub fn lays_out(&self) -> bool {
        self.holds() && self.text("layout") != Some("none")
    }

    /// Whether it is a frame of some kind.
    pub fn holds(&self) -> bool {
        matches!(self.kind.as_str(), "frame" | "variants")
    }

    /// Whether it stands apart from the layout around it.
    pub fn is_free(&self) -> bool {
        self.text("layoutPosition") == Some("absolute")
    }
}

/// A part of a use, as its component has it.
#[derive(Clone, Debug)]
pub(crate) struct Found {
    pub raw: Raw,
    /// The way to it: the uses it is in, and then the part.
    pub path: Vec<Spot>,
}

/// Every file an import needs.
#[derive(Debug)]
pub(crate) struct World {
    pub sources: Vec<Source>,
    /// Whether every component should be in one of them.
    pub is_whole: bool,
}

impl World {
    /// Reads the libraries a design uses, and the ones those use.
    pub fn open(pen: Pen, files: &dyn Fetch, report: &mut Report) -> Self {
        let mut world = Self {
            sources: Vec::new(),
            is_whole: true,
        };
        world.add(String::new(), pen);
        let mut next = 0;
        while next < world.sources.len() {
            for (name, path) in world.sources[next].pen.libraries() {
                let from = beside(&world.sources[next].from, &path);
                let known = world.sources.iter().position(|source| source.from == from);
                let library = known.or_else(|| {
                    let pen = files
                        .fetch(&from)
                        .and_then(|bytes| Pen::read(&bytes).map_err(|error| error.to_string()));
                    match pen {
                        Ok(pen) => Some(world.add(from, pen)),
                        Err(why) => {
                            report.missing(&path, &why);
                            None
                        }
                    }
                });
                if let Some(file) = library {
                    let link = Link { name, path, file };
                    world.sources[next].libraries.push(link);
                }
            }
            next += 1;
        }
        world
    }

    fn add(&mut self, from: String, mut pen: Pen) -> usize {
        pen.moved(|path| beside(&from, path));
        self.sources.push(Source {
            ids: Ids::new(&pen),
            from,
            pen,
            libraries: Vec::new(),
        });
        self.sources.len() - 1
    }

    pub fn node(&self, spot: Spot) -> &Node {
        self.sources[spot.file].pen.get(spot.at)
    }

    /// The file behind one of `file`'s names for a library.
    pub fn library(&self, file: usize, name: &str) -> Option<usize> {
        self.sources[file]
            .libraries
            .iter()
            .find(|link| link.name == name)
            .map(|link| link.file)
    }

    /// What `file` calls a library.
    pub fn name_for(&self, file: usize, library: usize) -> Option<&str> {
        self.sources[file]
            .libraries
            .iter()
            .find(|link| link.file == library)
            .map(|link| link.name.as_str())
    }

    /// The node an ID stands for in one of the files.
    pub fn find(&self, file: usize, id: &str) -> Option<Spot> {
        if let Some(at) = self.sources[file].pen.find(id) {
            return Some(Spot { file, at });
        }
        let (name, id) = id.split_once(':')?;
        let file = self.library(file, name)?;
        let at = self.sources[file].pen.find(id)?;
        Some(Spot { file, at })
    }

    /// A node as it is written.
    pub fn raw(&self, spot: Spot) -> Raw {
        let node = self.node(spot);
        let spots = |all: &[At]| {
            all.iter()
                .map(|at| Spot {
                    file: spot.file,
                    at: *at,
                })
                .collect()
        };
        let mut raw = Raw {
            file: spot.file,
            kind: node.kind.clone(),
            keys: node.keys.clone(),
            children: spots(&node.children),
            in_layout: false,
        };
        if let Some(parent) = node.parent {
            let parent = Spot {
                file: spot.file,
                at: parent,
            };
            raw.in_layout = self.drawn(&self.raw_alone(parent)).lays_out();
        }
        // Naming its outermost layer is another way for a use to say
        // something about itself.
        if raw.kind == "ref"
            && let Some(root) = self.shown(&raw)
        {
            let id = &self.node(root).id;
            for change in &node.changes {
                if change.path.last() == Some(id) && change.path.len() == 1 {
                    Self::apply(&mut raw, change, spot.file);
                }
            }
        }
        raw
    }

    /// A node as it is written, without a look at what it is in.
    fn raw_alone(&self, spot: Spot) -> Raw {
        let node = self.node(spot);
        Raw {
            file: spot.file,
            kind: node.kind.clone(),
            keys: node.keys.clone(),
            children: Vec::new(),
            in_layout: false,
        }
    }

    /// Lays what a use says about a part over it.
    pub fn apply(raw: &mut Raw, change: &Change, file: usize) {
        raw.keys.extend(
            change
                .keys
                .iter()
                .map(|(key, value)| (key.clone(), value.clone())),
        );
        if let Some(children) = &change.children {
            raw.children = children.iter().map(|at| Spot { file, at: *at }).collect();
        }
    }

    /// The component a use shows, or the variant of it that it asks for.
    pub fn shown(&self, raw: &Raw) -> Option<Spot> {
        let of = self.find(raw.file, raw.text("ref")?)?;
        let node = self.node(of);
        if node.kind != "variants" {
            return Some(of);
        }
        let axes = node.keys.get("reusable")?.as_object()?;
        let wanted = raw.keys.get("variant").and_then(Json::as_object);
        let value = |axis: &str| {
            wanted
                .and_then(|wanted| wanted.get(axis))
                .or_else(|| axes.get(axis)?.get(0))
        };
        let variants: Vec<_> = node
            .children
            .iter()
            .map(|at| Spot {
                file: of.file,
                at: *at,
            })
            .filter(|spot| self.node(*spot).keys.contains_key("reusable"))
            .collect();
        let fits = |spot: &&Spot| match self.node(**spot).keys.get("reusable") {
            Some(Json::Object(is)) => is.iter().all(|(axis, is)| Some(is) == value(axis)),
            _ => true,
        };
        variants.iter().find(fits).or(variants.first()).copied()
    }

    /// What a node draws. A use draws its component's outermost layer, with
    /// what the use says about itself over it.
    pub fn drawn(&self, raw: &Raw) -> Raw {
        self.drawn_at(raw, 0)
    }

    fn drawn_at(&self, raw: &Raw, depth: usize) -> Raw {
        if raw.kind != "ref" || depth > DEEPEST {
            return raw.clone();
        }
        let Some(shown) = self.shown(raw) else {
            return raw.clone();
        };
        let node = self.node(shown);
        let written = Raw {
            children: node
                .children
                .iter()
                .map(|at| Spot {
                    file: shown.file,
                    at: *at,
                })
                .collect(),
            ..self.raw_alone(shown)
        };
        let mut drawn = self.drawn_at(&written, depth + 1);
        drawn.keys = self.seen_from(raw.file, drawn.file, drawn.keys);
        // Only the component is a component, not everything that uses it.
        drawn.keys.shift_remove("reusable");
        for (key, value) in &raw.keys {
            if key != "ref" && key != "variant" {
                drawn.keys.insert(key.clone(), value.clone());
            }
        }
        drawn.file = raw.file;
        drawn.in_layout = raw.in_layout;
        if !raw.children.is_empty() {
            drawn.children.clone_from(&raw.children);
        }
        drawn
    }

    /// Values from one file, with the names another file has for its
    /// variables.
    fn seen_from(&self, file: usize, from: usize, keys: JsonMap) -> JsonMap {
        if file == from {
            return keys;
        }
        let library = self.name_for(file, from);
        let mut keys = Json::Object(keys);
        rename(&mut keys, &|name| {
            if !self.sources[from].pen.variables.contains_key(name) {
                return None;
            }
            Some(match library {
                Some(library) => Json::String(format!("${library}:{name}")),
                // It is too far away to have a name here.
                None => self.literal(from, &Json::String(format!("${name}"))),
            })
        });
        match keys {
            Json::Object(keys) => keys,
            _ => JsonMap::new(),
        }
    }

    /// A part of a use, as the component has it before the use changes it.
    pub fn part(&self, user: &Raw, path: &[String]) -> Option<Found> {
        self.part_at(user, path, 0)
    }

    fn part_at(&self, user: &Raw, path: &[String], depth: usize) -> Option<Found> {
        if depth > DEEPEST {
            return None;
        }
        let mut found = self.part_in(self.shown(user)?, path, depth)?;
        found.raw.keys = self.seen_from(user.file, found.raw.file, found.raw.keys);
        found.raw.file = user.file;
        Some(found)
    }

    /// A part of a component, or of anything else that holds nodes.
    fn part_in(&self, holder: Spot, path: &[String], depth: usize) -> Option<Found> {
        if self.node(holder).kind == "ref" {
            // It adds no step of its own.
            return self.part_of(holder, path, depth + 1);
        }
        let (first, rest) = path.split_first()?;
        let spot = self.inside(holder, first)?;
        self.further(spot, rest, depth)
    }

    /// The node itself, or a part of it when there is more to the path.
    fn further(&self, spot: Spot, rest: &[String], depth: usize) -> Option<Found> {
        if rest.is_empty() {
            return Some(Found {
                raw: self.raw(spot),
                path: vec![spot],
            });
        }
        if self.node(spot).kind != "ref" {
            // Frames on the way aren't steps, but some files name them.
            return self.part_in(spot, rest, depth + 1);
        }
        // What stands in for a part is found where it is written.
        for change in &self.node(spot).changes {
            if let Some(at) = change.instead
                && rest.starts_with(&change.path)
            {
                let instead = Spot {
                    file: spot.file,
                    at,
                };
                return self.further(instead, &rest[change.path.len()..], depth + 1);
            }
        }
        if let Some(found) = self.part_of(spot, rest, depth + 1) {
            let mut found = found;
            found.path.insert(0, spot);
            return Some(found);
        }
        let given = self.inside(spot, &rest[0])?;
        self.further(given, &rest[1..], depth + 1)
    }

    /// A part of a use, with what that use changes about it.
    fn part_of(&self, user: Spot, path: &[String], depth: usize) -> Option<Found> {
        let written = self.raw_alone(user);
        let mut found = self.part_at(&written, path, depth)?;
        for change in &self.node(user).changes {
            // The same part can be named with or without the frames it is in.
            let is_same = change.path == path
                || change.path.last() == path.last()
                    && self
                        .part_at(&written, &change.path, depth)
                        .is_some_and(|other| other.path == found.path);
            if is_same {
                Self::apply(&mut found.raw, change, user.file);
            }
        }
        Some(found)
    }

    /// The node with this ID, if it is somewhere inside another.
    fn inside(&self, holder: Spot, id: &str) -> Option<Spot> {
        let pen = &self.sources[holder.file].pen;
        let at = pen.find(id)?;
        let mut above = pen.get(at).parent;
        while let Some(parent) = above {
            if parent == holder.at {
                return Some(Spot {
                    file: holder.file,
                    at,
                });
            }
            above = pen.get(parent).parent;
        }
        None
    }
}

/// Changes every variable's name in a value.
fn rename(json: &mut Json, new: &dyn Fn(&str) -> Option<Json>) {
    match json {
        Json::String(text) => {
            if let Some(json_for) = text.strip_prefix('$').and_then(new) {
                *json = json_for;
            }
        }
        Json::Array(all) => all.iter_mut().for_each(|json| rename(json, new)),
        Json::Object(map) => map.values_mut().for_each(|json| rename(json, new)),
        _ => {}
    }
}

/// Where a path beside one file is, from the folder everything else is
/// measured from.
fn beside(from: &str, path: &str) -> String {
    let is_whole = path.starts_with('/')
        || path
            .split('/')
            .next()
            .is_some_and(|first| first.contains(':'));
    let Some((folder, _)) = from.rsplit_once('/').filter(|_| !is_whole) else {
        return path.to_owned();
    };
    let mut steps: Vec<&str> = folder.split('/').collect();
    for step in path.split('/') {
        match step {
            "." | "" => {}
            ".." if steps.last().is_some_and(|last| *last != "..") => {
                steps.pop();
            }
            step => steps.push(step),
        }
    }
    steps.join("/")
}

#[cfg(test)]
#[path = "world_tests.rs"]
mod tests;
