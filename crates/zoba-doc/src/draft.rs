//
//  Zoba
//  draft.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Edits that haven't happened yet.
//!
//! A [`Draft`] starts from a snapshot and changes a copy. [`Draft::finish`]
//! gives the new version and what changed. A draft that is dropped, because
//! part of it failed or a drag was cancelled, leaves no trace.
//!
//! Every way of editing goes through here: the canvas, the inspector and the
//! agents. So this is where the rules live that keep a design whole.

use std::collections::{HashMap, HashSet};

use serde_json::Value as Json;
use zoba_file::{
    DEEPEST, Id, IdMaker, JsonMap, Key, Kind, Layer, LayoutMode, Path, Ref, Theme, Value,
};

use crate::{
    Delta, Document, EditError, Spec, Why,
    document::{axes_of, of},
    loose::{self, Setting},
    names::{a, did_you_mean},
    node::Rect,
    spec::LATER,
};

mod clip;
mod graft;
mod links;
mod lists;
mod parts;

pub use lists::NewComment;

/// Where among its siblings a layer goes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum At {
    /// Under all the others, or first in a row.
    Start,
    /// On top of all the others, or last in a row.
    #[default]
    End,
    /// At this place, counting from 0.
    Index(usize),
    /// Just before another layer.
    Before(Id),
    /// Just after another layer.
    After(Id),
}

/// What happens to the uses of a component that is being removed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Users {
    /// The component stays, and the caller is told.
    #[default]
    Refuse,
    /// They become plain layers that look the same.
    Detach,
    /// They go too.
    Remove,
}

/// Changes to a design that haven't happened yet.
#[derive(Debug)]
pub struct Draft {
    before: Document,
    doc: Document,
    ids: IdMaker,
    /// Things that worked, but may not be what was meant.
    warnings: Vec<String>,
    /// Components by name, until one changes.
    named: Option<HashMap<String, Vec<Ref>>>,
}

impl Draft {
    /// Starts changing a design.
    #[must_use]
    pub fn new(doc: &Document) -> Self {
        Self::with_ids(doc, IdMaker::default())
    }

    /// Starts changing a design, with IDs from a maker of your own.
    #[must_use]
    pub fn with_ids(doc: &Document, ids: IdMaker) -> Self {
        Self {
            before: doc.clone(),
            doc: doc.clone(),
            ids,
            warnings: Vec::new(),
            named: None,
        }
    }

    /// The design with the changes so far.
    #[must_use]
    pub const fn doc(&self) -> &Document {
        &self.doc
    }

    /// The design as it was at the start.
    #[must_use]
    pub const fn before(&self) -> &Document {
        &self.before
    }

    /// What worked, but may not be what was meant.
    #[must_use]
    pub fn warnings(&self) -> &[String] {
        &self.warnings
    }

    /// Forgets the warnings so far, once somebody has been told.
    pub fn forget_warnings(&mut self) {
        self.warnings.clear();
    }

    /// Adds a warning.
    pub fn warn(&mut self, warning: impl Into<String>) {
        self.warnings.push(warning.into());
    }

    /// The new version, and what changed.
    #[must_use]
    pub fn finish(self) -> (Document, Delta) {
        let delta = Delta::between(&self.before, &self.doc);
        (self.doc, delta)
    }

    /// Where a layer is, from its ID, its path, or its name when only one
    /// layer has it.
    ///
    /// # Errors
    ///
    /// Says what else it could be when nothing, or more than one thing, fits.
    pub fn find(&self, wanted: &str) -> Result<Path, EditError> {
        let wanted = wanted.trim();
        if let Ok(path) = wanted.parse::<Path>()
            && self.exists(&path)
        {
            return Ok(path);
        }
        let mut named: Vec<&Layer> = self
            .doc
            .layers()
            .filter(|layer| layer.name() == wanted)
            .map(|layer| &**layer)
            .collect();
        match named.as_slice() {
            [layer] => return Ok(layer.id.into()),
            [] => {}
            _ => {
                named.sort_by_cached_key(|layer| self.doc.place_in_order(layer.id));
                let page = self.page_named(wanted);
                let and_page = if page.is_some() { " and a page" } else { "" };
                let page = page.map(|id| format!("{id} for the page"));
                let own =
                    |layer: &&Layer| format!("{} in {}", layer.id, self.called(&layer.parent));
                let list: Vec<String> = page
                    .into_iter()
                    .chain(named.iter().take(8).map(own))
                    .collect();
                let more = if named.len() > 8 { ", and more" } else { "" };
                return Err(EditError::new(
                    Why::Unclear,
                    format!(
                        "{} layers{and_page} are called \"{wanted}\". Use an ID: {}{more}",
                        named.len(),
                        list.join(", ")
                    ),
                ));
            }
        }
        if let Some((holder, part)) = wanted.split_once('/')
            && let Ok(holder) = self.find(holder)
        {
            return self.part_named(&holder, part);
        }
        if let Some(page) = self.page_named(wanted) {
            return Ok(page.into());
        }
        let names: HashSet<&str> = self
            .doc
            .layers()
            .filter_map(|layer| layer.get(Key::Name).map(|_| layer.name()))
            .collect();
        Err(EditError::not_found(format!(
            "there is no layer `{wanted}`{}",
            did_you_mean(wanted, names)
        )))
    }

    fn page_named(&self, wanted: &str) -> Option<Id> {
        let mut pages = self.doc.pages().iter();
        pages.find(|page| &*page.name == wanted).map(|page| page.id)
    }

    /// Whether a path leads to a page, a layer or a part that is there.
    fn exists(&self, path: &Path) -> bool {
        match path.as_id() {
            Some(id) => self.doc.layer(id).is_some() || self.doc.page(id).is_some(),
            None => self.part(path).is_ok(),
        }
    }

    /// A page or layer, in words.
    #[must_use]
    pub fn called(&self, path: &Path) -> String {
        self.doc.called(path)
    }

    fn layer(&self, id: Id) -> Result<&Layer, EditError> {
        self.doc.layer(id).map(|layer| &**layer).ok_or_else(|| {
            let what = if self.doc.page(id).is_some() {
                "is a page, not a layer"
            } else {
                "isn't there. It may have been removed"
            };
            EditError::not_found(format!("{id} {what}"))
        })
    }

    /// Changes a layer in place.
    fn change(&mut self, id: Id, change: impl FnOnce(&mut Layer)) -> Result<(), EditError> {
        let mut layer = self.layer(id)?.clone();
        let was_component = is_component_or_set(&layer);
        change(&mut layer);
        if was_component || is_component_or_set(&layer) {
            self.named = None;
        }
        if self.doc.layer(id).is_some_and(|now| **now != layer) {
            self.doc.put(layer);
        }
        Ok(())
    }

    /// Whether layers can be put here, and how they will be placed.
    fn can_hold(&self, into: &Path) -> Result<LayoutMode, EditError> {
        if let Some(id) = into.as_id() {
            if self.doc.page(id).is_some() {
                return Ok(LayoutMode::Free);
            }
            let layer = self.layer(id)?;
            if layer.kind.holds_layers() {
                return Ok(layer.layout());
            }
            if layer.kind != Kind::Use {
                return Err(EditError::new(
                    Why::Place,
                    format!(
                        "{} can't hold layers. Put them in a frame",
                        self.called(into)
                    ),
                ));
            }
        }
        self.slot(into)
    }

    fn index(&self, into: &Path, at: At) -> Result<usize, EditError> {
        let ids = self.doc.children(into);
        let beside = |id: Id| {
            ids.iter().position(|child| *child == id).ok_or_else(|| {
                EditError::new(
                    Why::Place,
                    format!("{} isn't in {}", self.called(&id.into()), self.called(into)),
                )
            })
        };
        Ok(match at {
            At::Start => 0,
            At::End => ids.len(),
            At::Index(index) => index.min(ids.len()),
            At::Before(id) => beside(id)?,
            At::After(id) => beside(id)? + 1,
        })
    }

    /// How many layers there are from the page down to here.
    fn depth(&self, path: &Path) -> usize {
        let id = path.first();
        usize::from(self.doc.layer(id).is_some()) + self.doc.above(id).count()
    }

    fn fits(&self, into: &Path, depth: usize) -> Result<(), EditError> {
        if self.depth(into) + depth > DEEPEST {
            return Err(EditError::new(
                Why::Place,
                format!("layers can be nested {DEEPEST} deep at most"),
            ));
        }
        Ok(())
    }

    /// Makes a layer, with everything in it.
    ///
    /// # Errors
    ///
    /// Says why it can't go there, or which of its values can't be used.
    pub fn insert(&mut self, into: &Path, at: At, spec: &Spec) -> Result<Id, EditError> {
        self.can_hold(into)?;
        self.fits(into, spec.depth())?;
        let index = self.index(into, at)?;
        let mut later = Vec::new();
        let id = self.make(into, spec, &mut later);
        self.doc.attach(id, into, index);
        self.finish_later(&later)?;
        self.check_loops(id)?;
        Ok(id)
    }

    /// Makes a layer an agent described.
    ///
    /// # Errors
    ///
    /// As [`Self::insert`], and when the description can't be understood.
    pub fn insert_json(&mut self, into: &Path, at: At, json: &Json) -> Result<Id, EditError> {
        self.insert_drawn(into, at, json, &mut |_| None)
    }

    /// The same, for a layer that is drawn: a path that says nothing about its
    /// place or size stands where its data says, as in an SVG. `outline` finds
    /// the box around the data of a path.
    ///
    /// # Errors
    ///
    /// As [`Self::insert_json`].
    pub fn insert_drawn(
        &mut self,
        into: &Path,
        at: At,
        json: &Json,
        outline: &mut dyn FnMut(&str) -> Option<Rect>,
    ) -> Result<Id, EditError> {
        let inside = self.can_hold(into)?;
        let mut spec = Spec::read(json, inside, &mut self.warnings)?;
        spec.stand(inside, outline);
        self.insert(into, at, &spec)
    }

    /// Puts a new layer and its children in the map. The caller lists it.
    fn make(&mut self, parent: &Path, spec: &Spec, later: &mut Vec<(Id, Key, Json)>) -> Id {
        let doc = &self.doc;
        let id = spec
            .id
            .filter(|id| !doc.knows(*id))
            .unwrap_or_else(|| self.ids.next(|id| doc.knows(id)));
        let mut layer = Layer::new(id, parent.clone(), spec.kind.clone());
        for (key, value) in spec.props.iter() {
            layer.set(key, value.clone());
        }
        if is_component_or_set(&layer) {
            self.named = None;
        }
        self.doc.put(layer);
        later.extend(
            spec.later
                .iter()
                .map(|(key, json)| (id, *key, json.clone())),
        );
        let inside = Path::from(id);
        let children: Vec<Id> = spec
            .children
            .iter()
            .map(|child| self.make(&inside, child, later))
            .collect();
        self.doc.list(&inside, children);
        id
    }

    /// Reads the keys that had to wait for the whole tree, in an order where
    /// each has what it needs.
    fn finish_later(&mut self, later: &[(Id, Key, Json)]) -> Result<(), EditError> {
        for key in LATER {
            for (id, _, json) in later.iter().filter(|(_, later, _)| later == key) {
                self.set_later(*id, *key, Some(json))
                    .map_err(|error| error.on(&self.called(&(*id).into())))?;
            }
        }
        Ok(())
    }

    /// Refuses a component that would end up inside itself, anywhere in what
    /// was just put in or changed.
    fn check_loops(&self, id: Id) -> Result<(), EditError> {
        let mut around: HashSet<Id> = self.doc.above(id).map(|layer| layer.id).collect();
        let inside = self.doc.subtree(id);
        if around.is_empty() && !inside.iter().any(|layer| is_component_or_set(layer)) {
            return Ok(());
        }
        for user in inside.iter().filter(|layer| layer.kind == Kind::Use) {
            let Some(component) = of(user).filter(|of| of.library.is_none()) else {
                continue;
            };
            around.extend(self.doc.above(user.id).map(|layer| layer.id));
            around.insert(user.id);
            if self.reaches(component.id, &around, &mut HashSet::new()) {
                return Err(EditError::new(
                    Why::Loop,
                    format!(
                        "{} can't be used here, because it would be inside itself",
                        self.called(&component.id.into())
                    ),
                ));
            }
        }
        Ok(())
    }

    /// Whether showing a component would show any of `around` again.
    fn reaches(&self, component: Id, around: &HashSet<Id>, seen: &mut HashSet<Id>) -> bool {
        if around.contains(&component) {
            return true;
        }
        if !seen.insert(component) {
            return false;
        }
        self.doc
            .subtree(component)
            .iter()
            .filter(|layer| layer.kind == Kind::Use)
            .filter_map(|layer| of(layer))
            .filter(|of| of.library.is_none())
            .any(|of| self.reaches(of.id, around, seen))
    }

    /// Changes a layer, or a part of a use, the way an agent wrote it.
    /// `null` clears a key.
    ///
    /// # Errors
    ///
    /// Says what isn't there or can't be used.
    pub fn update(&mut self, path: &Path, map: &JsonMap) -> Result<(), EditError> {
        if let Some(page) = path.as_id().filter(|id| self.doc.page(*id).is_some()) {
            return self.update_page(page, map);
        }
        let (kind, now, inside) = if let Some(id) = path.as_id() {
            let layer = self.layer(id)?.clone();
            let inside = self.layout_around(&layer);
            (layer.kind.clone(), layer, inside)
        } else {
            let part = self.part(path)?;
            (
                if part.of.is_some() {
                    Kind::Use
                } else {
                    part.layer.kind.clone()
                },
                (*part.layer).clone(),
                LayoutMode::Free,
            )
        };
        let called = self.called(path);
        let from = self.warnings.len();
        let named = map
            .get("type")
            .or_else(|| map.get("kind"))
            .and_then(Json::as_str)
            .and_then(loose::kind_named)
            .map(|(kind, _)| kind);
        let kind = named.unwrap_or(kind);
        let loose = loose::read(
            map,
            &kind,
            Setting {
                inside,
                now: Some(&now),
                letters: None,
            },
            &mut self.warnings,
        )
        .map_err(|error| EditError::from(error).on(&called))?;
        for warning in &mut self.warnings[from..] {
            *warning = format!("{called}: {warning}");
        }
        if let Some(kind) = loose.kind.filter(|kind| *kind != now.kind) {
            self.become_kind(path, &kind)?;
        }
        let (later, plain): (Vec<_>, Vec<_>) = loose
            .keys
            .into_iter()
            .partition(|(key, _)| LATER.contains(key));
        for (key, json) in plain {
            let value = json
                .map(|json| key.read(&json))
                .transpose()
                .map_err(|error| EditError::from(error).on(&called))?;
            self.set(path, key, value)
                .map_err(|error| error.on(&called))?;
        }
        for wanted in LATER {
            for (key, json) in later.iter().filter(|(key, _)| key == wanted) {
                match path.as_id() {
                    Some(id) => self.set_later(id, *key, json.as_ref()),
                    None => self.set_later_on_part(path, *key, json.as_ref()),
                }
                .map_err(|error| error.on(&called))?;
            }
        }
        if let Some(children) = loose.children {
            self.refill(path, &children)?;
        }
        if let Some(id) = path.as_id() {
            self.check_loops(id)?;
        }
        Ok(())
    }

    /// How the layer around this one places it.
    fn layout_around(&self, layer: &Layer) -> LayoutMode {
        self.doc
            .layer(layer.parent.first())
            .map_or(LayoutMode::Free, |parent| parent.layout())
    }

    /// Swaps everything inside a layer for something else.
    fn refill(&mut self, path: &Path, children: &[Json]) -> Result<(), EditError> {
        let inside = self.can_hold(path)?;
        for child in self.doc.children(path).to_vec() {
            self.remove(&child.into(), Users::Refuse)?;
        }
        for child in children {
            let spec = Spec::read(child, inside, &mut self.warnings)?;
            self.insert(path, At::End, &spec)?;
        }
        Ok(())
    }

    fn become_kind(&mut self, path: &Path, kind: &Kind) -> Result<(), EditError> {
        let Some(id) = path.as_id() else {
            return Err(EditError::new(
                Why::Place,
                format!(
                    "{} is part of a component, so its type can't change. Use `replace`",
                    self.called(path)
                ),
            ));
        };
        if !kind.holds_layers() && !self.doc.children(path).is_empty() {
            return Err(EditError::new(
                Why::Place,
                format!(
                    "{} has layers inside it, and {} can't hold any",
                    self.called(path),
                    a(kind.name())
                ),
            ));
        }
        self.change(id, |layer| {
            layer.kind = kind.clone();
            let odd: Vec<Key> = layer
                .props()
                .iter()
                .map(|(key, _)| key)
                .filter(|key| !key.fits(kind))
                .collect();
            for key in odd {
                layer.remove(key);
            }
        })
    }

    /// Sets or clears one key of a layer, or of a part of a use.
    ///
    /// # Errors
    ///
    /// Says when the layer or part isn't there.
    pub fn set(&mut self, path: &Path, key: Key, value: Option<Value>) -> Result<(), EditError> {
        let Some(id) = path.as_id() else {
            return self.set_part(path, key, value);
        };
        if let Some(name) = self.name_on_use(id, key) {
            return self.set_named(id, name, key, value);
        }
        self.change(id, |layer| {
            // Words and runs both say what a text says. The last one set wins.
            match (key, &value) {
                (Key::Text, Some(_)) => layer.remove(Key::Runs),
                (Key::Runs, Some(_)) => layer.remove(Key::Text),
                _ => None,
            };
            match value {
                Some(value) => layer.set(key, value),
                None => {
                    layer.remove(key);
                }
            }
        })
    }

    /// Takes a layer out, with everything in it. A part of a use is hidden
    /// instead, because the component still has it.
    ///
    /// # Errors
    ///
    /// Refuses a component that is in use, unless `users` says what to do.
    pub fn remove(&mut self, path: &Path, users: Users) -> Result<(), EditError> {
        let Some(id) = path.as_id() else {
            self.part(path)?;
            return self.set_part(path, Key::Hidden, Some(Value::Toggle(true.into())));
        };
        if self.doc.page(id).is_some() {
            return self.remove_page(id, users);
        }
        self.layer(id)?;
        self.let_go(id, users)?;
        // Letting go can take the layer with it, when it was in one of the uses.
        if self.doc.layer(id).is_some()
            && self
                .doc
                .cut(id)
                .iter()
                .any(|layer| is_component_or_set(layer))
        {
            self.named = None;
        }
        Ok(())
    }

    /// Settles what happens to uses of the components in a layer that is
    /// about to go.
    fn let_go(&mut self, id: Id, users: Users) -> Result<(), EditError> {
        let going = self.doc.subtree(id);
        let inside: HashSet<Id> = going.iter().map(|layer| layer.id).collect();
        for component in going.iter().filter(|layer| is_component_or_set(layer)) {
            let left: Vec<Id> = self
                .doc
                .uses_of(component.id)
                .into_iter()
                .filter(|user| !inside.contains(user))
                .collect();
            if left.is_empty() {
                continue;
            }
            match users {
                Users::Refuse => {
                    let (who, them) = if left.len() == 1 {
                        ("1 layer uses".to_owned(), "it")
                    } else {
                        (format!("{} layers use", left.len()), "them")
                    };
                    return Err(EditError::new(
                        Why::InUse,
                        format!(
                            "{who} {}, so it wasn't removed. Say `uses: \"detach\"` to turn {them} into plain layers, or `uses: \"remove\"` to remove {them} too",
                            self.called(&component.id.into())
                        ),
                    ));
                }
                Users::Detach => {
                    for user in left {
                        self.detach_from(user, component.id)?;
                    }
                }
                Users::Remove => {
                    for user in left {
                        if self.doc.layer(user).is_some() {
                            self.remove(&user.into(), users)?;
                        }
                    }
                }
            }
        }
        Ok(())
    }

    /// Moves a layer, with everything in it.
    ///
    /// # Errors
    ///
    /// Says why it can't go there.
    pub fn move_to(&mut self, path: &Path, into: &Path, at: At) -> Result<(), EditError> {
        let Some(id) = path.as_id() else {
            return Err(EditError::new(
                Why::Place,
                format!(
                    "{} is part of a component, so it can't move. Change the component, or detach this use of it",
                    self.called(path)
                ),
            ));
        };
        if self.doc.page(id).is_some() {
            return Err(EditError::new(
                Why::Place,
                "a page can't go inside a layer. To reorder pages, use `movePage`",
            ));
        }
        let layer = self.layer(id)?;
        let from = layer.parent.clone();
        let stands_in = layer.get(Key::Replaces).is_some();
        self.can_hold(into)?;
        if self.doc.is_inside(into.first(), id) {
            return Err(EditError::new(
                Why::Loop,
                format!("{} can't go inside itself", self.called(path)),
            ));
        }
        if matches!(at, At::Before(beside) | At::After(beside) if beside == id) {
            return Ok(());
        }
        let depth = self
            .doc
            .subtree(id)
            .iter()
            .map(|layer| self.depth(&layer.id.into()))
            .max()
            .unwrap_or(1)
            + 1
            - self.depth(path);
        self.fits(into, depth)?;
        let index = self.index(into, at)?;
        // Places are counted with the layer still where it was.
        let before = if from == *into {
            self.doc
                .children(into)
                .iter()
                .position(|child| *child == id)
                .is_some_and(|now| now < index)
        } else {
            false
        };
        let index = if before && !matches!(at, At::Index(_)) {
            index - 1
        } else {
            index
        };
        self.doc.unlist(id);
        self.doc.attach(id, into, index);
        if stands_in {
            // It takes the place of a part only in the use it was made for.
            self.change(id, |layer| {
                layer.remove(Key::Replaces);
            })?;
        }
        self.check_loops(id)
    }

    /// Puts what an agent described in a layer's place, as [`Self::replace`]
    /// does.
    ///
    /// # Errors
    ///
    /// As [`Self::replace`], and when the description can't be understood.
    pub fn replace_json(&mut self, path: &Path, json: &Json) -> Result<Id, EditError> {
        self.replace_drawn(path, json, &mut |_| None)
    }

    /// The same, for a layer that is drawn. `outline` finds the box around the data of a path, as in
    /// [`Self::insert_drawn`].
    ///
    /// # Errors
    ///
    /// As [`Self::replace_json`].
    pub fn replace_drawn(
        &mut self,
        path: &Path,
        json: &Json,
        outline: &mut dyn FnMut(&str) -> Option<Rect>,
    ) -> Result<Id, EditError> {
        let inside = match path.as_id() {
            Some(id) => self.layout_around(self.layer(id)?),
            None => LayoutMode::Free,
        };
        let mut spec = Spec::read(json, inside, &mut self.warnings)?;
        spec.stand_inside(outline);
        self.replace(path, &spec)
    }

    /// Puts something else in a layer's place. A layer keeps its ID, so
    /// comments and overrides still find it. A part of a use gets a layer
    /// that stands in for it there and nowhere else.
    ///
    /// # Errors
    ///
    /// As [`Self::insert`].
    pub fn replace(&mut self, path: &Path, spec: &Spec) -> Result<Id, EditError> {
        let Some(id) = path.as_id() else {
            return self.stand_in(path, spec);
        };
        let old = self.layer(id)?.clone();
        let into = old.parent.clone();
        self.fits(&into, spec.depth())?;
        self.let_go(id, Users::Refuse)?;
        for child in self
            .doc
            .subtree(id)
            .iter()
            .skip(1)
            .map(|layer| layer.id)
            .collect::<Vec<_>>()
        {
            if self.doc.layer(child).is_some() {
                self.doc.cut(child);
            }
        }
        let mut later = Vec::new();
        let made = self.make(
            &into,
            &Spec {
                id: None,
                ..spec.clone()
            },
            &mut later,
        );
        let mut new = self.layer(made)?.clone();
        let children = self.doc.children(&made.into()).to_vec();
        self.doc.list(&made.into(), Vec::new());
        self.doc.layers.remove(&made);
        new.id = id;
        for key in [
            Key::X,
            Key::Y,
            Key::Place,
            Key::Pin,
            Key::Span,
            Key::Replaces,
        ] {
            if let (None, Some(value)) = (new.get(key), old.get(key)) {
                new.set(key, value.clone());
            }
        }
        self.named = None;
        self.doc.put(new);
        self.doc.list(&id.into(), Vec::new());
        for (index, child) in children.into_iter().enumerate() {
            self.doc.attach(child, &id.into(), index);
        }
        for (owner, ..) in &mut later {
            if *owner == made {
                *owner = id;
            }
        }
        self.finish_later(&later)?;
        self.check_loops(id)?;
        Ok(id)
    }

    /// The component meant by an ID or a name, and the variant of it when
    /// one was named.
    pub(crate) fn component_named(
        &mut self,
        wanted: &str,
    ) -> Result<(Ref, Option<Theme>), EditError> {
        let wanted = wanted.trim();
        if let Ok(of) = wanted.parse::<Ref>()
            && let Some(found) = self.doc.component(&of)
        {
            if let Some(set) = found.doc.variant_set(found.layer) {
                return Ok((
                    Ref {
                        library: of.library,
                        id: set.id,
                    },
                    crate::document::variant_of(found.layer).cloned(),
                ));
            }
            if is_component_or_set(found.layer) {
                return Ok((of, None));
            }
            return Err(EditError::new(
                Why::Place,
                format!(
                    "{} isn't a component. Set `component: true` on it first",
                    self.called(&of.id.into())
                ),
            ));
        }
        let named = self.components_by_name();
        let found = named.get(wanted).or_else(|| {
            let lower = wanted.to_lowercase();
            named
                .iter()
                .find(|(name, _)| name.to_lowercase() == lower)
                .map(|(_, found)| found)
        });
        match found.map(Vec::as_slice) {
            Some([of]) => return Ok((of.clone(), None)),
            Some(several) => {
                let list: Vec<String> = several.iter().map(ToString::to_string).collect();
                return Err(EditError::new(
                    Why::Unclear,
                    format!(
                        "{} components are called \"{wanted}\". Use an ID: {}",
                        several.len(),
                        list.join(", ")
                    ),
                ));
            }
            None => {}
        }
        // `Button/Danger` is a variant, by its own name.
        if let Some((set, variant)) = wanted.rsplit_once('/')
            && let Some([of]) = named.get(set.trim()).map(Vec::as_slice)
        {
            let of = of.clone();
            if let Some(found) = self.doc.component(&of)
                && let Some(layer) = found
                    .doc
                    .variants(found.layer.id)
                    .find(|layer| layer.name().eq_ignore_ascii_case(variant.trim()))
            {
                return Ok((of, crate::document::variant_of(layer).cloned()));
            }
        }
        let mut names: Vec<&str> = self
            .components_by_name()
            .keys()
            .map(String::as_str)
            .collect();
        names.sort_unstable();
        let hint = did_you_mean(wanted, names.iter().copied());
        let hint = if !hint.is_empty() {
            hint
        } else if names.is_empty() {
            ". This file has no components yet".into()
        } else {
            let shown: Vec<&str> = names.iter().copied().take(20).collect();
            format!(
                ". There is: {}{}",
                shown.join(", "),
                if names.len() > 20 { " and more" } else { "" }
            )
        };
        Err(EditError::not_found(format!(
            "there is no component `{wanted}`{hint}"
        )))
    }

    /// Every component that can be used here. Those in libraries also go by
    /// `library:name`.
    fn components_by_name(&mut self) -> &HashMap<String, Vec<Ref>> {
        if self.named.is_none() {
            let mut named: HashMap<String, Vec<Ref>> = HashMap::new();
            for layer in self.doc.components() {
                named
                    .entry(layer.name().to_owned())
                    .or_default()
                    .push(layer.id.into());
            }
            for (library, doc) in self.doc.linked() {
                for layer in doc.components() {
                    let of = Ref {
                        library: Some(library.clone()),
                        id: layer.id,
                    };
                    named
                        .entry(format!("{library}:{}", layer.name()))
                        .or_default()
                        .push(of.clone());
                    // This file's own components come first.
                    if !named
                        .get(layer.name())
                        .is_some_and(|found| found.iter().any(|of| of.library.is_none()))
                    {
                        named.entry(layer.name().to_owned()).or_default().push(of);
                    }
                }
            }
            self.named = Some(named);
        }
        self.named.get_or_insert_default()
    }
}

/// Whether a layer is a component, or a set of variants.
pub(crate) fn is_component_or_set(layer: &Layer) -> bool {
    layer.is_component() || axes_of(layer).is_some()
}

#[cfg(test)]
#[path = "draft_tests.rs"]
mod tests;
