//
//  Zoba
//  expand.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Turns uses of components into the layers they show.
//!
//! Each use opens a [`Scope`]: the component's own layers, seen through what
//! the use changes. Scopes nest, because components use components. The
//! outermost change wins, so a screen can always have the last word over the
//! component it uses.
//!
//! A part's path is the use's path and then the part's ID. When a component's
//! outermost layer is itself a use, it adds no step of its own.

use std::{collections::HashMap, fmt, sync::Arc};

use smallvec::SmallVec;
use zoba_file::{Id, Key, Kind, Layer, Path, PropDef, PropDefs, Props, Ref, Value};

use crate::{
    Component, Document,
    document::{of, variant_of},
};

/// The deepest uses may be nested inside each other.
pub(crate) const DEEPEST: usize = 48;

/// Why a use doesn't show what it should.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UseProblem {
    /// Its component isn't in this file or its libraries.
    NoComponent(Ref),
    /// The component contains itself.
    Loop(Ref),
    /// It sets a named part the component doesn't have, or to a value that
    /// part can't take.
    Set {
        /// The name.
        name: Arc<str>,
        /// What is wrong.
        why: String,
    },
}

impl fmt::Display for UseProblem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoComponent(of) => write!(f, "its component, `{of}`, isn't in the file"),
            Self::Loop(of) => write!(f, "its component, `{of}`, is inside itself"),
            Self::Set { name, why } => write!(f, "`{name}` can't be set: {why}"),
        }
    }
}

/// A layer as it is shown, with every use taken apart.
#[derive(Clone, Debug)]
pub struct Part<'a> {
    /// The way to it.
    pub path: Path,
    /// The layer, with everything the uses around it change.
    pub layer: Arc<Layer>,
    /// The component it shows, when it is a use.
    pub of: Option<Ref>,
    /// The components it shows. There is more than one when a component's
    /// outermost layer is itself a use. The use's own component is first.
    pub shows: SmallVec<[Component<'a>; 1]>,
    /// The design it was drawn in, whose variables it follows.
    pub doc: &'a Document,
    /// Keys that were changed from another design, whose variables those
    /// values follow.
    pub outer: Vec<(Key, &'a Document)>,
    /// What is inside it.
    pub children: Vec<Part<'a>>,
    /// What is wrong with it.
    pub problems: Vec<UseProblem>,
}

impl<'a> Part<'a> {
    /// The design whose variables a key's value follows.
    #[must_use]
    pub fn doc_for(&self, key: Key) -> &'a Document {
        self.outer
            .iter()
            .rev()
            .find(|(outer, _)| *outer == key)
            .map_or(self.doc, |(_, doc)| doc)
    }

    /// The part at a path, here or further in.
    #[must_use]
    pub fn find(&self, path: &Path) -> Option<&Self> {
        if self.path == *path {
            return Some(self);
        }
        self.children.iter().find_map(|child| child.find(path))
    }

    /// Visits it and everything inside it, parents first.
    pub fn walk<'p>(&'p self, visit: &mut impl FnMut(&'p Self)) {
        visit(self);
        for child in &self.children {
            child.walk(visit);
        }
    }
}

/// Takes apart one layer and everything inside it.
#[must_use]
pub fn expand(doc: &Document, id: Id) -> Option<Part<'_>> {
    let file = Scope {
        outer: None,
        doc,
        opened: None,
    };
    let layer = doc.layer(id)?;
    Some(file.part(layer, 0))
}

/// The use that opened a scope.
struct Opened {
    /// The use, as the design around it knows it.
    id: Id,
    /// The use's full path, which its parts' paths start with.
    base: Path,
    /// What it changes, by each part's path from here.
    changes: HashMap<Path, Props>,
    /// The component it shows.
    component: Id,
}

/// The layers of one design, seen through the uses that led to it.
struct Scope<'a, 's> {
    outer: Option<&'s Scope<'a, 's>>,
    doc: &'a Document,
    /// `None` for the file itself.
    opened: Option<Opened>,
}

/// Keys a use has for itself, and never passes on to its component.
pub(crate) const OWN: &[Key] = &[
    Key::Of,
    Key::Set,
    Key::Override,
    Key::Variant,
    Key::Replaces,
];

/// Keys a component has for itself, and never gives to its uses.
pub const UNSHARED: &[Key] = &[
    Key::Component,
    Key::Props,
    Key::Variant,
    Key::X,
    Key::Y,
    Key::Place,
    Key::Pin,
    Key::Span,
    Key::Locked,
    Key::Hidden,
    Key::About,
];

impl<'a> Scope<'a, '_> {
    /// Every scope from here outwards that a use opened, with the design
    /// around that use.
    fn outwards(&self) -> impl Iterator<Item = (&Opened, &Self)> {
        let mut at = Some(self);
        std::iter::from_fn(move || {
            let scope = at?;
            let (opened, outer) = (scope.opened.as_ref()?, scope.outer?);
            at = Some(outer);
            Some((opened, outer))
        })
    }

    fn path(&self, id: Id) -> Path {
        self.opened
            .as_ref()
            .map_or_else(|| id.into(), |opened| opened.base.join(id))
    }

    /// How the design around `opened` writes the path of a part inside it.
    fn as_written(opened: &Opened, path: &Path) -> Path {
        path.steps()[opened.base.steps().len()..]
            .iter()
            .fold(Path::from(opened.id), |path, step| path.join(*step))
    }

    /// A layer of this scope's design, or whatever stands in for it.
    fn part(&self, layer: &Arc<Layer>, depth: usize) -> Part<'a> {
        let path = self.path(layer.id);
        // The outermost replacement wins, so go through them all.
        let mut stand_in = None;
        for (opened, outer) in self.outwards() {
            let written = Self::as_written(opened, &path);
            let found = outer
                .doc
                .children(&opened.id.into())
                .iter()
                .filter_map(|id| outer.doc.layer(*id))
                .find(|layer| replaces(layer) == Some(&written));
            if let Some(found) = found {
                stand_in = Some((found, outer));
            }
        }
        if let Some((layer, outer)) = stand_in {
            return outer.part(layer, depth + 1);
        }

        let mut merged = Merged {
            layer: Arc::clone(layer),
            outer: Vec::new(),
            doc: self.doc,
        };
        for (opened, outer) in self.outwards() {
            let inner = path.steps()[opened.base.steps().len()..].iter().copied();
            if let Some(changes) = join(inner).and_then(|inner| opened.changes.get(&inner)) {
                merged.change(changes.iter(), outer.doc);
            }
        }
        if merged.layer.kind == Kind::Use {
            self.use_of(merged, path, layer.id, depth)
        } else {
            let children = self.inside(&path, layer.id, depth);
            merged.into_part(path, None, children)
        }
    }

    /// What is inside a frame: what a use around it put there, or its own.
    fn inside(&self, path: &Path, id: Id, depth: usize) -> Vec<Part<'a>> {
        if depth > DEEPEST * 4 {
            return Vec::new();
        }
        let mut filling = None;
        for (opened, outer) in self.outwards() {
            let written = Self::as_written(opened, path);
            let is_root = written.as_id().is_some();
            let ids: SmallVec<[Id; 8]> = outer
                .doc
                .children(&written)
                .iter()
                .copied()
                // Beside what fills its outermost layer, a use holds the
                // layers that stand in for its parts.
                .filter(|id| {
                    !is_root
                        || outer
                            .doc
                            .layer(*id)
                            .is_some_and(|layer| replaces(layer).is_none())
                })
                .collect();
            if !ids.is_empty() {
                filling = Some((ids, outer));
            }
        }
        match filling {
            Some((ids, outer)) => ids
                .iter()
                .filter_map(|id| outer.doc.layer(*id))
                .map(|layer| outer.part(layer, depth + 1))
                .collect(),
            None => self
                .doc
                .children(&id.into())
                .iter()
                .filter_map(|id| self.doc.layer(*id))
                .map(|layer| self.part(layer, depth + 1))
                .collect(),
        }
    }

    /// Shows a component in place of a use.
    fn use_of(&self, merged: Merged<'a>, path: Path, id: Id, depth: usize) -> Part<'a> {
        let Some(of) = of(&merged.layer).cloned() else {
            return merged.into_part(path, None, Vec::new());
        };
        // A component swapped in from around this scope is that design's.
        let home = merged.doc_for(Key::Of);
        let Some(shown) = home.shown_by(&of, variant_of(&merged.layer)) else {
            let mut part = merged.into_part(path, Some(of.clone()), Vec::new());
            part.problems.push(UseProblem::NoComponent(of));
            return part;
        };
        let inside_itself = std::ptr::eq(self.doc, shown.doc)
            && self.doc.above(id).any(|layer| layer.id == shown.layer.id);
        let loops = inside_itself
            || self
                .outwards()
                .any(|(opened, _)| opened.component == shown.layer.id)
            || depth > DEEPEST * 4;
        let nested = self.outwards().count();
        if loops || nested > DEEPEST {
            let mut part = merged.into_part(path, Some(of.clone()), Vec::new());
            part.problems.push(UseProblem::Loop(of));
            return part;
        }

        let mut problems = Vec::new();
        let changes = changes(&merged.layer, home, &of, shown, &mut problems);
        let root_changes = changes.get(&Path::from(shown.layer.id)).cloned();
        let inner = Scope {
            outer: Some(self),
            doc: shown.doc,
            opened: Some(Opened {
                id,
                base: path.clone(),
                changes,
                component: shown.layer.id,
            }),
        };

        let mut root = Merged {
            layer: Arc::clone(shown.layer),
            outer: Vec::new(),
            doc: shown.doc,
        };
        {
            let layer = Arc::make_mut(&mut root.layer);
            unshare(layer, shown);
            layer.id = path.last();
            layer.parent = merged.layer.parent.clone();
        }
        if let Some(changes) = &root_changes {
            root.change(changes.iter(), self.doc);
        }
        for (key, value) in merged
            .layer
            .props()
            .iter()
            .filter(|(key, _)| !OWN.contains(key))
        {
            root.change(std::iter::once((key, value)), merged.doc_for(key));
        }

        let mut part = if root.layer.kind == Kind::Use {
            // The component is itself a use, so its parts are this use's.
            inner.use_of(root, path, shown.layer.id, depth + 1)
        } else {
            let children = inner.inside(&path, shown.layer.id, depth + 1);
            root.into_part(path, None, children)
        };
        part.of = Some(of);
        part.shows.insert(0, shown);
        part.problems.extend(problems);
        part
    }
}

/// A layer while the changes around it are being applied.
struct Merged<'a> {
    layer: Arc<Layer>,
    outer: Vec<(Key, &'a Document)>,
    doc: &'a Document,
}

impl<'a> Merged<'a> {
    fn change<'v>(&mut self, changes: impl Iterator<Item = (Key, &'v Value)>, from: &'a Document) {
        let layer = Arc::make_mut(&mut self.layer);
        for (key, value) in changes {
            apply(layer, key, value);
            self.outer.retain(|(outer, _)| *outer != key);
            if !std::ptr::eq(self.doc, from) {
                self.outer.push((key, from));
            }
        }
    }

    fn doc_for(&self, key: Key) -> &'a Document {
        self.outer
            .iter()
            .find(|(outer, _)| *outer == key)
            .map_or(self.doc, |(_, doc)| doc)
    }

    fn into_part(self, path: Path, of: Option<Ref>, children: Vec<Part<'a>>) -> Part<'a> {
        Part {
            path,
            layer: self.layer,
            of,
            shows: SmallVec::new(),
            doc: self.doc,
            outer: self.outer,
            children,
            problems: Vec::new(),
        }
    }
}

/// Leaves a component's outermost layer with only what its uses get from it.
pub(crate) fn unshare(layer: &mut Layer, shown: Component<'_>) {
    // On a component that is itself a use, the variant says what it shows.
    let is_use = shown.layer.kind == Kind::Use;
    for key in UNSHARED
        .iter()
        .filter(|key| !is_use || **key != Key::Variant)
    {
        layer.remove(*key);
    }
    // A variant is named for what sets it apart, so a use goes by the set.
    if let Some(name) = shown
        .doc
        .variant_set(shown.layer)
        .and_then(|set| set.get(Key::Name))
    {
        layer.set(Key::Name, name.clone());
    }
}

/// Changes one key of a layer from around it. Named parts, overrides and
/// themes add to what is already there. Anything else takes its place.
pub(crate) fn apply(layer: &mut Layer, key: Key, value: &Value) {
    let value = match (layer.get(key), value) {
        (Some(Value::Set(old)), Value::Set(new)) => {
            let mut all = (**old).clone();
            all.0.extend(
                new.0
                    .iter()
                    .map(|(name, value)| (Arc::clone(name), value.clone())),
            );
            Value::Set(all.into())
        }
        (Some(Value::Overrides(old)), Value::Overrides(new)) => {
            let mut all = (**old).clone();
            for (path, props) in &new.0 {
                all.0.entry(path.clone()).or_default().extend(props);
            }
            Value::Overrides(all.into())
        }
        (Some(Value::Theme(old)), Value::Theme(new)) if key == Key::Theme => {
            Value::Theme(old.with(new).into())
        }
        _ => value.clone(),
    };
    // Words and runs both say what a text says, so the new one is what shows.
    match key {
        Key::Text => layer.remove(Key::Runs),
        Key::Runs => layer.remove(Key::Text),
        _ => None,
    };
    layer.set(key, value);
}

pub(crate) fn join(mut steps: impl Iterator<Item = Id>) -> Option<Path> {
    let first = steps.next()?;
    Some(steps.fold(Path::from(first), |path, step| path.join(step)))
}

pub(crate) fn replaces(layer: &Layer) -> Option<&Path> {
    match layer.get(Key::Replaces) {
        Some(Value::Path(path)) => Some(path),
        _ => None,
    }
}

/// The named parts a component offers: its own, its variant set's, and those
/// of the component it shows when it is itself a use.
pub(crate) fn props_of(component: Component<'_>) -> PropDefs {
    let mut props = PropDefs::default();
    let mut at = component;
    for _ in 0..DEEPEST {
        for layer in std::iter::once(at.layer).chain(at.doc.variant_set(at.layer)) {
            let Some(Value::PropDefs(more)) = layer.get(Key::Props) else {
                continue;
            };
            for (name, def) in &more.0 {
                if props.get(name).is_some() {
                    continue;
                }
                let is_root = def.layer.as_id() == Some(at.layer.id);
                let layer = if is_root {
                    component.layer.id.into()
                } else {
                    def.layer.clone()
                };
                props.0.push((
                    Arc::clone(name),
                    PropDef {
                        layer,
                        key: def.key,
                    },
                ));
            }
        }
        let Some(next) = of(at.layer).and_then(|of| at.doc.shown_by(of, variant_of(at.layer)))
        else {
            break;
        };
        at = next;
    }
    props
}

/// Everything a use changes, by the path of each part from the component in.
pub(crate) fn changes(
    layer: &Layer,
    home: &Document,
    of: &Ref,
    shown: Component<'_>,
    problems: &mut Vec<UseProblem>,
) -> HashMap<Path, Props> {
    let mut changes: HashMap<Path, Props> = HashMap::new();
    if let Some(Value::Set(set)) = layer.get(Key::Set) {
        let props = props_of(shown);
        // A name may be for another variant, which isn't a mistake.
        let known = |name: &str| {
            home.component(of).is_some_and(|set| {
                set.doc.variants(set.layer.id).any(|variant| {
                    props_of(Component {
                        doc: set.doc,
                        layer: variant,
                    })
                    .get(name)
                    .is_some()
                })
            })
        };
        for (name, json) in &set.0 {
            match props.get(name).map(|def| (def, def.key.read(json))) {
                Some((def, Ok(value))) => changes
                    .entry(def.layer.clone())
                    .or_default()
                    .set(def.key, value),
                Some((_, Err(error))) => problems.push(UseProblem::Set {
                    name: Arc::clone(name),
                    why: error.to_string(),
                }),
                None if known(name) => {}
                None => problems.push(UseProblem::Set {
                    name: Arc::clone(name),
                    why: "the component has no part with this name".into(),
                }),
            }
        }
    }
    if let Some(Value::Overrides(overrides)) = layer.get(Key::Override) {
        for (path, props) in &overrides.0 {
            changes.entry(path.clone()).or_default().extend(props);
        }
    }
    changes
}

#[cfg(test)]
#[path = "expand_tests.rs"]
mod tests;
