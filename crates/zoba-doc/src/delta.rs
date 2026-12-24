//
//  Zoba
//  delta.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What an edit changed, and how to do the same to a design that has moved
//! on since.
//!
//! One rule serves undo, redo and files changed outside Zoba: a change from
//! `before` to `after` is made only where the design still says `before`.
//! Where somebody has changed the same thing since, theirs stays, and the
//! caller is told. Undo is an edit turned around, then applied this way.

use std::{
    collections::{BTreeMap, BTreeSet, HashSet},
    fmt,
    hash::Hash,
    sync::Arc,
};

use imbl::{OrdMap, ordmap::DiffItem};
use zoba_file::{
    Asset, AssetId, Axis, Bind, Comment, Header, Id, JsonMap, Key, Layer, Library, Name, Overrides,
    Page, Path, Props, SetValues, Theme, Value, Var,
};

use crate::{Document, Used};

/// The old and new version of one thing. `None` means it isn't there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Change<T> {
    /// What it was.
    pub before: Option<T>,
    /// What it became.
    pub after: Option<T>,
}

impl<T> Change<T> {
    fn reversed(self) -> Self {
        Self {
            before: self.after,
            after: self.before,
        }
    }
}

type Pair<T> = Option<(T, T)>;

/// Everything that differs between two versions of a design.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Delta {
    pub(crate) header: Pair<Header>,
    pub(crate) libraries: Pair<Arc<Vec<Library>>>,
    pub(crate) axes: Pair<Arc<Vec<Axis>>>,
    pub(crate) vars: Pair<Arc<Vec<Arc<Var>>>>,
    pub(crate) pages: Pair<Arc<Vec<Page>>>,
    pub(crate) layers: BTreeMap<Id, Change<Arc<Layer>>>,
    pub(crate) children: BTreeMap<Path, Change<Arc<[Id]>>>,
    pub(crate) comments: BTreeMap<Id, Change<Arc<Comment>>>,
    pub(crate) assets: BTreeMap<AssetId, Change<Arc<Asset>>>,
    /// Lines of kinds this version doesn't know.
    pub(crate) unknown: Pair<Arc<Vec<JsonMap>>>,
}

/// What to do about removing something that somebody has changed, or put
/// something into, since.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Removing {
    /// Remove it anyway. For the user's own undo.
    Always,
    /// Leave it. For agents, and for files changed outside Zoba.
    IfUntouched,
}

/// Something that was left as it is, because somebody changed it since.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Kept {
    /// One key of a layer.
    Key(Id, Key),
    /// A layer's kind, place or existence.
    Layer(Id),
    /// A page.
    Page(Id),
    /// A comment.
    Comment(Id),
    /// A variable.
    Var(Name),
    /// An axis.
    Axis(Name),
    /// A library.
    Library(Name),
    /// The design's name.
    Name,
}

impl fmt::Display for Kept {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Key(id, key) => write!(f, "`{key}` of layer {id}"),
            Self::Layer(id) => write!(f, "layer {id}"),
            Self::Page(id) => write!(f, "page {id}"),
            Self::Comment(id) => write!(f, "comment {id}"),
            Self::Var(name) => write!(f, "variable `{name}`"),
            Self::Axis(name) => write!(f, "axis `{name}`"),
            Self::Library(name) => write!(f, "library `{name}`"),
            Self::Name => f.write_str("the design's name"),
        }
    }
}

/// A design with a delta applied.
#[derive(Clone, Debug)]
pub struct Applied {
    /// The design.
    pub doc: Document,
    /// What stayed as it was, because somebody changed it since.
    pub kept: Vec<Kept>,
}

/// What a change could make look different.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Touched {
    /// The layers directly on a page that hold the change, in either version.
    pub tops: BTreeSet<Id>,
    /// Those that are only somewhere else on their page now. They look the
    /// same, and so does everything made from them.
    pub moved: BTreeSet<Id>,
    /// Every changed layer, and all the layers around each.
    pub layers: BTreeSet<Id>,
    /// Variables.
    pub vars: BTreeSet<Name>,
    /// Pictures, scripts and shaders.
    pub assets: BTreeSet<AssetId>,
    /// Whether axes or libraries changed, which can matter to anything.
    pub everything: bool,
}

impl Touched {
    /// Whether a layer on a page, made from `used`, may look different.
    #[must_use]
    pub fn matters_to(&self, top: Id, used: &Used) -> bool {
        self.everything
            || self.tops.contains(&top)
            || used
                .components
                .iter()
                .any(|component| self.layers.contains(component))
            || used.vars.iter().any(|name| self.vars.contains(name))
            || used.assets.iter().any(|asset| self.assets.contains(asset))
    }
}

fn pair<T: PartialEq + Clone>(before: &T, after: &T) -> Pair<T> {
    (before != after).then(|| (before.clone(), after.clone()))
}

fn differences<K: Ord + Clone, V: PartialEq + Clone>(
    before: &OrdMap<K, V>,
    after: &OrdMap<K, V>,
) -> BTreeMap<K, Change<V>> {
    if before.ptr_eq(after) {
        return BTreeMap::new();
    }
    before
        .diff(after)
        .map(|item| match item {
            DiffItem::Add(key, new) => (
                key.clone(),
                Change {
                    before: None,
                    after: Some(new.clone()),
                },
            ),
            DiffItem::Remove(key, old) => (
                key.clone(),
                Change {
                    before: Some(old.clone()),
                    after: None,
                },
            ),
            DiffItem::Update {
                old: (key, old),
                new: (_, new),
            } => (
                key.clone(),
                Change {
                    before: Some(old.clone()),
                    after: Some(new.clone()),
                },
            ),
        })
        .collect()
}

fn turned<K: Ord, V>(changes: BTreeMap<K, Change<V>>) -> BTreeMap<K, Change<V>> {
    changes
        .into_iter()
        .map(|(key, change)| (key, change.reversed()))
        .collect()
}

fn swap<T>(pair: Pair<T>) -> Pair<T> {
    pair.map(|(before, after)| (after, before))
}

impl Delta {
    /// Everything that changed from one version to another.
    #[must_use]
    pub fn between(before: &Document, after: &Document) -> Self {
        Self {
            header: pair(&before.header, &after.header),
            libraries: pair(&before.libraries, &after.libraries),
            axes: pair(&before.axes, &after.axes),
            vars: pair(&before.vars, &after.vars),
            pages: pair(&before.pages, &after.pages),
            layers: differences(&before.layers, &after.layers),
            children: differences(&before.children, &after.children),
            comments: differences(&before.comments, &after.comments),
            assets: differences(&before.assets, &after.assets),
            unknown: pair(&before.unknown, &after.unknown),
        }
    }

    /// Whether nothing changed.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// The same change, the other way round.
    #[must_use]
    pub fn reversed(self) -> Self {
        Self {
            header: swap(self.header),
            libraries: swap(self.libraries),
            axes: swap(self.axes),
            vars: swap(self.vars),
            pages: swap(self.pages),
            layers: turned(self.layers),
            children: turned(self.children),
            comments: turned(self.comments),
            assets: turned(self.assets),
            unknown: swap(self.unknown),
        }
    }

    /// This change and then `next`, as one. Only right when nothing else
    /// happened in between.
    #[must_use]
    pub fn then(self, next: Self) -> Self {
        fn join<T: PartialEq>(first: Pair<T>, second: Pair<T>) -> Pair<T> {
            match (first, second) {
                (Some((before, _)), Some((_, after))) => {
                    (before != after).then_some((before, after))
                }
                (first, second) => first.or(second),
            }
        }
        fn join_all<K: Ord, V: PartialEq>(
            mut first: BTreeMap<K, Change<V>>,
            second: BTreeMap<K, Change<V>>,
        ) -> BTreeMap<K, Change<V>> {
            for (key, change) in second {
                let before = match first.remove(&key) {
                    Some(earlier) => earlier.before,
                    None => change.before,
                };
                if before != change.after {
                    first.insert(
                        key,
                        Change {
                            before,
                            after: change.after,
                        },
                    );
                }
            }
            first
        }
        Self {
            header: join(self.header, next.header),
            libraries: join(self.libraries, next.libraries),
            axes: join(self.axes, next.axes),
            vars: join(self.vars, next.vars),
            pages: join(self.pages, next.pages),
            layers: join_all(self.layers, next.layers),
            children: join_all(self.children, next.children),
            comments: join_all(self.comments, next.comments),
            assets: join_all(self.assets, next.assets),
            unknown: join(self.unknown, next.unknown),
        }
    }

    /// The layers that changed.
    pub fn layers(&self) -> impl Iterator<Item = (Id, &Change<Arc<Layer>>)> {
        self.layers.iter().map(|(id, change)| (*id, change))
    }

    /// The comments that changed.
    pub fn comments(&self) -> impl Iterator<Item = (Id, &Change<Arc<Comment>>)> {
        self.comments.iter().map(|(id, change)| (*id, change))
    }

    /// The assets that changed.
    pub fn assets(&self) -> impl Iterator<Item = (&AssetId, &Change<Arc<Asset>>)> {
        self.assets.iter()
    }

    /// The lists of children that changed.
    pub fn children(&self) -> impl Iterator<Item = (&Path, &Change<Arc<[Id]>>)> {
        self.children.iter()
    }

    /// Whether the design's own lines changed: its name, libraries, axes,
    /// variables or pages.
    #[must_use]
    pub const fn changes_lists(&self) -> bool {
        self.header.is_some()
            || self.libraries.is_some()
            || self.axes.is_some()
            || self.vars.is_some()
            || self.pages.is_some()
    }

    /// Whether it uses other libraries now, or finds them elsewhere.
    #[must_use]
    pub const fn changes_libraries(&self) -> bool {
        self.libraries.is_some()
    }

    /// The variables that differ, by name.
    #[must_use]
    pub fn vars(&self) -> BTreeSet<Name> {
        let Some((before, after)) = &self.vars else {
            return BTreeSet::new();
        };
        let find =
            |list: &[Arc<Var>], name: &Name| list.iter().find(|var| var.name == *name).cloned();
        before
            .iter()
            .chain(after.iter())
            .map(|var| &var.name)
            .filter(|name| find(before, name) != find(after, name))
            .cloned()
            .collect()
    }

    /// What may look different now.
    #[must_use]
    pub fn touched(&self, before: &Document, after: &Document) -> Touched {
        let mut touched = Touched {
            everything: self.axes.is_some() || self.libraries.is_some(),
            vars: self.vars(),
            assets: self.assets.keys().cloned().collect(),
            ..Touched::default()
        };
        let is_top = |id: Id| [before, after].iter().all(|doc| doc.top_of(id) == Some(id));
        let mut changed: BTreeSet<Id> = self.children.keys().map(Path::first).collect();
        for (id, change) in &self.layers {
            if !changed.contains(id) && is_top(*id) && only_moved(change) {
                touched.moved.insert(*id);
            } else {
                changed.insert(*id);
            }
        }
        for id in changed {
            for doc in [before, after] {
                if doc.layer(id).is_some() {
                    touched.layers.insert(id);
                    touched.layers.extend(doc.above(id).map(|layer| layer.id));
                    touched.tops.extend(doc.top_of(id));
                }
            }
        }
        touched
    }

    /// Makes the same change to a design that may have moved on.
    #[must_use]
    pub fn apply(&self, now: &Document, removing: Removing) -> Applied {
        self.work_on(now, removing, false)
    }

    /// Makes the same change to a design that has gone on since, and has the
    /// last word wherever somebody changed the same thing. This is for what
    /// the user does by hand. Only layers that are gone stay gone.
    #[must_use]
    pub fn impose(&self, now: &Document) -> Document {
        self.work_on(now, Removing::Always, true).doc
    }

    fn work_on(&self, now: &Document, removing: Removing, wins: bool) -> Applied {
        let mut work = Work {
            delta: self,
            now,
            doc: now.clone(),
            kept: BTreeSet::new(),
            removing,
            wins,
        };
        work.lists();
        work.put_back();
        work.change();
        work.remove();
        work.reorder();
        work.comments();
        work.assets();
        work.drop_pages_and_vars();
        Applied {
            doc: work.doc,
            kept: work.kept.into_iter().collect(),
        }
    }
}

/// Whether a layer is the same but for its place, which is given in numbers.
fn only_moved(change: &Change<Arc<Layer>>) -> bool {
    let (Some(before), Some(after)) = (&change.before, &change.after) else {
        return false;
    };
    let mut moved = Layer::clone(before);
    for key in [Key::X, Key::Y] {
        let place = after.get(key).cloned();
        if !matches!(place, None | Some(Value::Number(Bind::Is(_)))) {
            return false;
        }
        moved.remove(key);
        if let Some(place) = place {
            moved.set(key, place);
        }
    }
    moved == **after
}

/// The keys two versions of a layer differ in.
pub(crate) fn changed_keys(before: &Layer, after: &Layer) -> BTreeSet<Key> {
    before
        .props()
        .iter()
        .chain(after.props().iter())
        .map(|(key, _)| key)
        .filter(|key| before.get(*key) != after.get(*key))
        .collect()
}

/// A delta being applied.
struct Work<'a> {
    delta: &'a Delta,
    /// The design as it was before anything was applied.
    now: &'a Document,
    doc: Document,
    kept: BTreeSet<Kept>,
    removing: Removing,
    /// Whether it has the last word on what somebody changed since.
    wins: bool,
}

impl Work<'_> {
    /// The lines that aren't layers. Pages and variables that should go wait
    /// until nothing is on them or follows them.
    fn lists(&mut self) {
        if let Some((before, after)) = &self.delta.header {
            if self.wins || self.doc.header.name == before.name {
                self.doc.header.name.clone_from(&after.name);
            } else if self.doc.header.name != after.name {
                self.kept.insert(Kept::Name);
            }
            if self.wins || self.doc.header.extra == before.extra {
                self.doc.header.extra.clone_from(&after.extra);
            }
        }
        if let Some((before, after)) = &self.delta.unknown {
            let mut lines = (*self.doc.unknown).clone();
            lines.retain(|line| after.contains(line) || !before.contains(line));
            for line in after.iter().filter(|line| !before.contains(line)) {
                if !lines.contains(line) {
                    lines.push(line.clone());
                }
            }
            self.doc.unknown = lines.into();
        }
        if let Some((before, after)) = &self.delta.libraries {
            let (list, kept) = merge_list(
                before,
                after,
                &self.doc.libraries,
                |library| library.name.clone(),
                Gone::Drop,
                self.wins,
            );
            self.doc.libraries = list.into();
            self.kept.extend(kept.into_iter().map(Kept::Library));
        }
        if let Some((before, after)) = &self.delta.axes {
            let (list, kept) = merge_list(
                before,
                after,
                &self.doc.axes,
                |axis| axis.name.clone(),
                Gone::Drop,
                self.wins,
            );
            self.doc.axes = list.into();
            self.kept.extend(kept.into_iter().map(Kept::Axis));
        }
        if let Some((before, after)) = &self.delta.vars {
            let (list, kept) = merge_list(
                before,
                after,
                &self.doc.vars,
                |var| var.name.clone(),
                Gone::Wait,
                self.wins,
            );
            self.doc.vars = list.into();
            self.kept.extend(kept.into_iter().map(Kept::Var));
        }
        if let Some((before, after)) = &self.delta.pages {
            let (list, kept) = merge_list(
                before,
                after,
                &self.doc.pages,
                |page| page.id,
                Gone::Wait,
                self.wins,
            );
            self.doc.pages = list.into();
            self.kept.extend(kept.into_iter().map(Kept::Page));
        }
    }

    fn put_back(&mut self) {
        let mut waiting: Vec<&Arc<Layer>> = self
            .delta
            .layers
            .values()
            .filter(|change| change.before.is_none())
            .filter_map(|change| change.after.as_ref())
            .collect();
        // Layers go in after what holds them. Each pass settles one more
        // level, and one that settles nothing means the rest have no home.
        while !waiting.is_empty() {
            let count = waiting.len();
            waiting.retain(|layer| {
                if let Some(there) = self.doc.layer(layer.id) {
                    if there != *layer {
                        self.kept.insert(Kept::Layer(layer.id));
                    }
                    return false;
                }
                if !self.doc.has_room(&layer.parent) {
                    return true;
                }
                self.doc.put(Arc::clone(layer));
                self.doc.attach(layer.id, &layer.parent, usize::MAX);
                false
            });
            if waiting.len() == count {
                self.kept
                    .extend(waiting.iter().map(|layer| Kept::Layer(layer.id)));
                return;
            }
        }
    }

    fn change(&mut self) {
        for (id, change) in &self.delta.layers {
            let (Some(before), Some(after)) = (&change.before, &change.after) else {
                continue;
            };
            let Some(now) = self.doc.layer(*id).cloned() else {
                self.kept.insert(Kept::Layer(*id));
                continue;
            };
            let mut layer = (*now).clone();
            if before.kind != after.kind {
                if self.wins || now.kind == before.kind {
                    layer.kind = after.kind.clone();
                } else if now.kind != after.kind {
                    self.kept.insert(Kept::Layer(*id));
                }
            }
            if before.extra != after.extra && (self.wins || now.extra == before.extra) {
                layer.extra.clone_from(&after.extra);
            }
            for key in changed_keys(before, after) {
                let own = [before.get(key), after.get(key), now.get(key)];
                let (value, clash) = merge(own, self.wins);
                match value {
                    Some(value) => layer.set(key, value),
                    None => {
                        layer.remove(key);
                    }
                }
                if clash {
                    self.kept.insert(Kept::Key(*id, key));
                }
            }
            if layer != *now {
                self.doc.put(layer);
            }
            if before.parent != after.parent && now.parent != after.parent {
                let fits = (self.wins || now.parent == before.parent)
                    && self.doc.has_room(&after.parent)
                    && !self.doc.is_inside(after.parent.first(), *id);
                if fits {
                    self.doc.unlist(*id);
                    self.doc.attach(*id, &after.parent, usize::MAX);
                } else {
                    self.kept.insert(Kept::Layer(*id));
                }
            }
        }
    }

    fn remove(&mut self) {
        let goes = |id: Id| {
            self.delta
                .layers
                .get(&id)
                .is_some_and(|change| change.after.is_none())
        };
        let mut staying: HashSet<Id> = HashSet::new();
        for id in self.delta.layers.keys().copied().filter(|id| goes(*id)) {
            if self.doc.layer(id).is_none() {
                continue;
            }
            // A layer goes or stays together with everything around it that
            // should go, so half of a card is never left behind.
            let top = self
                .doc
                .above(id)
                .filter(|layer| goes(layer.id))
                .last()
                .map_or(id, |layer| layer.id);
            if staying.contains(&top) {
                continue;
            }
            if self.removing == Removing::IfUntouched && self.is_touched(top) {
                staying.insert(top);
                self.kept.insert(Kept::Layer(top));
            } else {
                self.doc.cut(top);
            }
        }
    }

    /// Whether anybody else has changed, added to or used what is about to be
    /// removed.
    fn is_touched(&self, id: Id) -> bool {
        let inside = self.doc.subtree(id);
        let theirs = |layer: &Arc<Layer>| {
            self.delta.layers.get(&layer.id).is_none_or(|change| {
                change.after.is_some() || change.before.as_ref() != Some(layer)
            })
        };
        if inside.iter().any(theirs) {
            return true;
        }
        let going: HashSet<Id> = inside.iter().map(|layer| layer.id).collect();
        inside
            .iter()
            .filter(|layer| layer.is_component())
            .any(|component| {
                self.doc
                    .uses_of(component.id)
                    .iter()
                    .any(|user| !going.contains(user))
            })
    }

    fn reorder(&mut self) {
        for (parent, change) in &self.delta.children {
            let present: HashSet<Id> = self.doc.children(parent).iter().copied().collect();
            if present.len() < 2 {
                continue;
            }
            let ids = |list: &Option<Arc<[Id]>>| list.as_deref().unwrap_or_default().to_vec();
            let order = in_order(
                &ids(&change.before),
                &ids(&change.after),
                self.now.children(parent),
                self.doc.children(parent),
                &present,
            );
            self.doc.list(parent, order);
        }
    }

    fn comments(&mut self) {
        for (id, change) in &self.delta.comments {
            let now = self.doc.comments.get(id).cloned();
            match (&change.before, &change.after, now) {
                (None, Some(after), None) => {
                    if self.doc.page_of(after.on).is_some() {
                        self.doc.comments.insert(*id, Arc::clone(after));
                    } else {
                        self.kept.insert(Kept::Comment(*id));
                    }
                }
                (Some(before), None, Some(now)) => {
                    if now == *before || self.removing == Removing::Always {
                        self.doc.comments.remove(id);
                    } else {
                        self.kept.insert(Kept::Comment(*id));
                    }
                }
                (Some(before), Some(after), Some(now)) => {
                    let (comment, clash) = merge_comment(before, after, &now, self.wins);
                    if self.doc.page_of(comment.on).is_some() {
                        self.doc.comments.insert(*id, comment.into());
                    }
                    if clash {
                        self.kept.insert(Kept::Comment(*id));
                    }
                }
                (_, after, now) => {
                    if *after != now {
                        self.kept.insert(Kept::Comment(*id));
                    }
                }
            }
        }
    }

    fn assets(&mut self) {
        let mut removed: BTreeSet<&AssetId> = BTreeSet::new();
        for (id, change) in &self.delta.assets {
            match &change.after {
                Some(asset) => {
                    self.doc.assets.insert(id.clone(), Arc::clone(asset));
                }
                None => {
                    removed.insert(id);
                }
            }
        }
        if !removed.is_empty() {
            // Somebody else may have started using the same picture.
            let used = self.doc.references();
            for id in removed.into_iter().filter(|id| !used.assets.contains(*id)) {
                self.doc.assets.remove(id);
            }
        }
    }

    fn drop_pages_and_vars(&mut self) {
        if let Some((before, after)) = &self.delta.pages {
            for page in before
                .iter()
                .filter(|page| after.iter().all(|kept| kept.id != page.id))
            {
                let left = self.doc.children(&page.id.into()).to_vec();
                let changed =
                    self.doc.page(page.id).is_some_and(|now| now != page) || !left.is_empty();
                if self.doc.page(page.id).is_none() {
                    continue;
                }
                if self.doc.pages.len() < 2 || (changed && self.removing == Removing::IfUntouched) {
                    self.kept.insert(Kept::Page(page.id));
                    continue;
                }
                for id in left {
                    self.doc.cut(id);
                }
                let comments: Vec<Id> = self
                    .doc
                    .comments
                    .values()
                    .filter(|comment| comment.on == page.id)
                    .map(|comment| comment.id)
                    .collect();
                for comment in comments {
                    self.doc.comments.remove(&comment);
                }
                Arc::make_mut(&mut self.doc.pages).retain(|other| other.id != page.id);
            }
        }
        if let Some((before, after)) = &self.delta.vars {
            let gone: Vec<&Arc<Var>> = before
                .iter()
                .filter(|var| after.iter().all(|kept| kept.name != var.name))
                .filter(|var| self.doc.var(&var.name).is_some())
                .collect();
            if gone.is_empty() {
                return;
            }
            let used = (self.removing == Removing::IfUntouched).then(|| self.doc.references());
            for var in gone {
                let changed = self.doc.var(&var.name) != Some(var);
                if used
                    .as_ref()
                    .is_some_and(|used| changed || used.vars.contains(&var.name))
                {
                    self.kept.insert(Kept::Var(var.name.clone()));
                } else {
                    Arc::make_mut(&mut self.doc.vars).retain(|other| other.name != var.name);
                }
            }
        }
    }
}

/// What a value becomes, and whether some of it had been changed since.
///
/// Values set by name, overrides and themes are lists of separate choices, so
/// each entry is looked at on its own.
fn merge(all: [Option<&Value>; 3], wins: bool) -> Merged<Value> {
    let [before, after, now] = all;
    if now == before {
        return (after.cloned(), false);
    }
    if now == after {
        return (now.cloned(), false);
    }
    if let Some([before, after, now]) = entries(all, |value| match value {
        Value::Set(set) => Some(&set.0),
        _ => None,
    }) {
        let (all, clash) = merge_map(before, after, now, |b, a, n| {
            if n == b {
                (a.cloned(), false)
            } else {
                settle(a, n, wins)
            }
        });
        return (
            (!all.is_empty()).then(|| Value::Set(SetValues(all).into())),
            clash,
        );
    }
    if let Some([before, after, now]) = entries(all, |value| match value {
        Value::Theme(theme) => Some(&theme.0),
        _ => None,
    }) {
        let (all, clash) = merge_map(before, after, now, |b, a, n| {
            if n == b {
                (a.cloned(), false)
            } else {
                settle(a, n, wins)
            }
        });
        return (
            (!all.is_empty()).then(|| Value::Theme(Theme(all).into())),
            clash,
        );
    }
    if let Some([before, after, now]) = entries(all, |value| match value {
        Value::Overrides(all) => Some(&all.0),
        _ => None,
    }) {
        let (all, clash) = merge_map(before, after, now, |b, a, n| {
            let (props, clash) = merge_props(b, a, n, wins);
            ((!props.is_empty()).then_some(props), clash)
        });
        return (
            (!all.is_empty()).then(|| Value::Overrides(Overrides(all).into())),
            clash,
        );
    }
    settle(after, now, wins)
}

/// What becomes of something that both have changed, and whether the change
/// wasn't made.
fn settle<T: Clone + PartialEq>(after: Option<&T>, now: Option<&T>, wins: bool) -> Merged<T> {
    if wins {
        (after.cloned(), false)
    } else {
        (now.cloned(), now != after)
    }
}

/// The three versions as maps, when all that are there are of one kind.
pub(crate) fn entries<'v, K, V>(
    all: [Option<&'v Value>; 3],
    map: impl Fn(&'v Value) -> Option<&'v BTreeMap<K, V>>,
) -> Option<[Option<&'v BTreeMap<K, V>>; 3]> {
    let maps = all.map(|value| value.map(&map));
    let fits = maps.iter().all(|map| !matches!(map, Some(None)));
    fits.then(|| maps.map(Option::flatten))
}

type Merged<V> = (Option<V>, bool);

fn merge_map<K: Ord + Clone, V: Clone + PartialEq>(
    before: Option<&BTreeMap<K, V>>,
    after: Option<&BTreeMap<K, V>>,
    now: Option<&BTreeMap<K, V>>,
    merge: impl Fn(Option<&V>, Option<&V>, Option<&V>) -> Merged<V>,
) -> (BTreeMap<K, V>, bool) {
    let mut all = BTreeMap::new();
    let mut clashed = false;
    let keys: BTreeSet<&K> = [before, after, now]
        .into_iter()
        .flatten()
        .flat_map(BTreeMap::keys)
        .collect();
    for key in keys {
        let of = |map: Option<&'_ BTreeMap<K, V>>| map.and_then(|map| map.get(key)).cloned();
        let (before, after, now) = (of(before), of(after), of(now));
        // What the change left alone stays as it is, whatever that is now.
        let (value, clash) = if before == after {
            (now, false)
        } else {
            merge(before.as_ref(), after.as_ref(), now.as_ref())
        };
        clashed |= clash;
        if let Some(value) = value {
            all.insert(key.clone(), value);
        }
    }
    (all, clashed)
}

fn merge_props(
    before: Option<&Props>,
    after: Option<&Props>,
    now: Option<&Props>,
    wins: bool,
) -> (Props, bool) {
    let mut all = Props::default();
    let mut clashed = false;
    let keys: BTreeSet<Key> = [before, after, now]
        .into_iter()
        .flatten()
        .flat_map(|props| props.iter().map(|(key, _)| key))
        .collect();
    for key in keys {
        let of = |props: Option<&Props>| props.and_then(|props| props.get(key)).cloned();
        let (before, after, now) = (of(before), of(after), of(now));
        let (value, clash) = if before == after {
            (now, false)
        } else {
            merge([before.as_ref(), after.as_ref(), now.as_ref()], wins)
        };
        clashed |= clash;
        if let Some(value) = value {
            all.set(key, value);
        }
    }
    (all, clashed)
}

fn merge_comment(before: &Comment, after: &Comment, now: &Comment, wins: bool) -> (Comment, bool) {
    let mut comment = now.clone();
    let mut clashed = false;
    let mut field = |same: bool, already: bool, set: &mut dyn FnMut()| {
        if same || wins {
            set();
        } else if !already {
            clashed = true;
        }
    };
    if before.resolved != after.resolved {
        field(now.resolved == before.resolved, true, &mut || {
            comment.resolved = after.resolved;
        });
    }
    if before.first != after.first {
        field(
            now.first == before.first,
            now.first == after.first,
            &mut || comment.first = after.first.clone(),
        );
    }
    if (before.on, before.x, before.y) != (after.on, after.x, after.y) {
        let place = |comment: &Comment| (comment.on, comment.x, comment.y);
        field(
            place(now) == place(before),
            place(now) == place(after),
            &mut || (comment.on, comment.x, comment.y) = place(after),
        );
    }
    comment
        .replies
        .retain(|reply| after.replies.contains(reply) || !before.replies.contains(reply));
    for reply in after
        .replies
        .iter()
        .filter(|reply| !before.replies.contains(reply))
    {
        if !comment.replies.contains(reply) {
            comment.replies.push(reply.clone());
        }
    }
    comment.replies.sort_by(|a, b| a.at.cmp(&b.at));
    (comment, clashed)
}

/// What to do with entries of a list that should go.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Gone {
    /// Take them out.
    Drop,
    /// Leave them in for now, because something may still refer to them.
    Wait,
}

/// Applies a change to a list of named things, keeping an order both sides
/// would recognise.
fn merge_list<T: Clone + PartialEq, K: Clone + Eq + Hash + Ord>(
    before: &[T],
    after: &[T],
    now: &[T],
    name: impl Fn(&T) -> K,
    gone: Gone,
    wins: bool,
) -> (Vec<T>, Vec<K>) {
    let find = |list: &[T], key: &K| list.iter().find(|item| name(item) == *key).cloned();
    let mut kept = Vec::new();
    let mut result: BTreeMap<K, T> = now.iter().map(|item| (name(item), item.clone())).collect();
    let keys: BTreeSet<K> = before.iter().chain(after).map(&name).collect();
    for key in keys {
        let (b, a, n) = (find(before, &key), find(after, &key), find(now, &key));
        if b == a || n == a || (a.is_none() && gone == Gone::Wait) {
            continue;
        }
        if n != b && !wins {
            kept.push(key);
            continue;
        }
        match a {
            Some(item) => {
                result.insert(key, item);
            }
            None => {
                result.remove(&key);
            }
        }
    }
    let names = |list: &[T]| list.iter().map(&name).collect::<Vec<K>>();
    let present: HashSet<K> = result.keys().cloned().collect();
    let order = in_order(
        &names(before),
        &names(after),
        &names(now),
        &names(now),
        &present,
    );
    (
        order
            .into_iter()
            .filter_map(|key| result.remove(&key))
            .collect(),
        kept,
    )
}

/// The order of `present` after a change from `before` to `after`.
///
/// When nobody has reordered the list since `before`, it takes the order of
/// `after`. Otherwise it keeps the order it has. Either way, what only one
/// side knows stays beside its neighbour. `listed` is only for things none of
/// the three mention.
fn in_order<K: Clone + Eq + Hash>(
    before: &[K],
    after: &[K],
    now: &[K],
    listed: &[K],
    present: &HashSet<K>,
) -> Vec<K> {
    let shared = |list: &[K], other: &HashSet<&K>| {
        list.iter()
            .filter(|key| other.contains(key))
            .cloned()
            .collect::<Vec<K>>()
    };
    let set = |list: &'_ [K]| list.iter().cloned().collect::<HashSet<K>>();
    let (known_before, known_now) = (set(before), set(now));
    let same =
        shared(now, &known_before.iter().collect()) == shared(before, &known_now.iter().collect());
    let (base, rest) = if same { (after, now) } else { (now, after) };
    let mut order: Vec<K> = Vec::with_capacity(present.len());
    let mut placed: HashSet<K> = HashSet::with_capacity(present.len());
    for key in base.iter().filter(|key| present.contains(key)) {
        if placed.insert(key.clone()) {
            order.push(key.clone());
        }
    }
    for list in [rest, listed] {
        let mut previous: Option<&K> = None;
        for key in list.iter().filter(|key| present.contains(key)) {
            if placed.insert(key.clone()) {
                let at = previous
                    .and_then(|previous| order.iter().position(|other| other == previous))
                    .map_or(0, |at| at + 1);
                order.insert(at, key.clone());
            }
            previous = Some(key);
        }
    }
    order
}

#[cfg(test)]
#[path = "delta_tests.rs"]
mod tests;
