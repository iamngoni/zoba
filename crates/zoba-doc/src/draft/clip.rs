//
//  Zoba
//  clip.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Layers taken out of a design, and put in the same or another one.
//!
//! What is taken out is a small design of its own. Its first page has the
//! layers, and with them come the pictures, variables, libraries and
//! components they need to look the same elsewhere.

use std::{
    collections::{BTreeMap, HashMap, HashSet},
    sync::Arc,
};

use zoba_file::{AssetId, Id, Key, Kind, Name, Path, PropDef, PropDefs, Ref, Refs, Value};

use super::{At, Draft, is_component_or_set};
use crate::{
    Component, Document, EditError, References,
    document::of,
    expand::{expand, replaces},
};

/// Where the components are that a clip needs and doesn't have on its page.
const COMPONENTS: &str = "Components";

/// Points what came from elsewhere at what it is called here.
#[derive(Default)]
struct Settle {
    layers: HashMap<Id, Id>,
    vars: BTreeMap<Name, Name>,
    assets: BTreeMap<AssetId, AssetId>,
    libraries: BTreeMap<Name, Name>,
}

/// The library a name such as `kit:brand` belongs to, and the rest.
fn library_of(name: &str) -> Option<(&str, &str)> {
    name.split_once(':')
}

impl Settle {
    fn renamed(&self, name: &Name) -> Option<Name> {
        let (library, rest) = library_of(name)?;
        let new = self.libraries.get(library)?;
        Some(format!("{new}:{rest}").into())
    }
}

impl Refs for Settle {
    fn var(&mut self, name: &Name) -> Option<Name> {
        self.vars.get(name).cloned().or_else(|| self.renamed(name))
    }

    fn asset(&mut self, id: &AssetId) -> Option<AssetId> {
        self.assets.get(id).cloned()
    }

    fn screen(&mut self, id: Id) -> Option<Id> {
        self.layers.get(&id).copied()
    }

    fn component(&mut self, of: &Ref) -> Option<Ref> {
        match &of.library {
            None => self.layers.get(&of.id).map(|id| Ref::from(*id)),
            Some(name) => {
                let new = match library_of(name) {
                    Some(_) => self.renamed(name)?,
                    None => self.libraries.get(name)?.clone(),
                };
                Some(Ref {
                    library: Some(new),
                    id: of.id,
                })
            }
        }
    }
}

impl Document {
    /// Some of its layers in a design of their own, with everything they
    /// need. Layers inside others of them come along with those anyway, and
    /// parts of a use become plain layers.
    #[must_use]
    pub fn clip(&self, layers: &[Path]) -> Self {
        let mut draft = Draft::new(&Self::new(self.name(), self.id(), self.id()));
        let page = draft.ids.next(|id| self.knows(id));
        draft.doc = Self::new(self.name(), self.id(), page);
        let is_inside = |path: &Path| {
            let around = self.above(path.first()).map(|layer| Path::from(layer.id));
            let steps = (1..path.steps().len()).scan(None, |way: &mut Option<Path>, at| {
                let step = path.steps()[at - 1];
                let next = way.take().map_or(Path::from(step), |way| way.join(step));
                *way = Some(next.clone());
                Some(next)
            });
            around.chain(steps).any(|outer| layers.contains(&outer))
        };
        let mut tops: Vec<&Path> = layers.iter().filter(|path| !is_inside(path)).collect();
        tops.sort_by_cached_key(|path| self.place_in_order(path.first()));
        tops.dedup();
        for path in tops {
            if let Some(id) = path.as_id() {
                draft.doc.take_in(self, id, page);
            } else if let Some(part) = expand(self, path.first())
                && let Some(part) = part.find(path)
            {
                let id = draft.flatten(self, part, &page.into());
                draft.doc.attach(id, &page.into(), usize::MAX);
            }
        }
        draft.fetch_components(self);
        let mut clip = draft.doc;
        let found = clip.references();
        clip.fetch_vars(self, &found);
        for id in &found.assets {
            if let Some(asset) = self.asset(id) {
                clip.assets.insert(id.clone(), Arc::clone(asset));
            }
        }
        let named = found.vars.iter().filter_map(|name| library_of(name));
        let used = found.components.iter().filter_map(|of| {
            let name: &str = of.library.as_ref()?;
            Some(library_of(name).map_or(name, |(library, _)| library))
        });
        let used: HashSet<&str> = named.map(|(library, _)| library).chain(used).collect();
        let libraries = self.libraries().iter();
        clip.libraries = Arc::new(
            libraries
                .filter(|library| used.contains(&*library.name))
                .cloned()
                .collect(),
        );
        clip.link(Arc::clone(&self.linked));
        clip
    }

    /// Puts a layer of another design on a page, with everything in it and
    /// the same IDs.
    fn take_in(&mut self, from: &Self, id: Id, page: Id) {
        for layer in from.subtree(id) {
            let own = Path::from(layer.id);
            let lists = std::iter::once((&own, from.children(&own)))
                .chain(from.filled(layer.id).map(|(path, ids)| (path, &**ids)));
            for (parent, ids) in lists.filter(|(_, ids)| !ids.is_empty()) {
                self.list(parent, ids.to_vec());
            }
            self.put(Arc::clone(&layer));
        }
        if let Some(layer) = self.layer(id) {
            let mut layer = (**layer).clone();
            // By itself it stands in for nothing.
            layer.remove(Key::Replaces);
            self.put(layer);
        }
        self.attach(id, &page.into(), usize::MAX);
    }

    /// The variables something refers to, those they refer to themselves, and
    /// what decides which of their values counts.
    fn fetch_vars(&mut self, from: &Self, found: &References) {
        let mut waiting: Vec<Name> = found.vars.iter().cloned().collect();
        let mut wanted: HashSet<Name> = HashSet::new();
        while let Some(name) = waiting.pop() {
            let Some(var) = from.var(&name) else { continue };
            if !wanted.insert(name) {
                continue;
            }
            let mut inner = References::default();
            for value in std::iter::once(&var.value).chain(var.when.iter().map(|(_, value)| value))
            {
                value.map_refs(&mut inner);
            }
            waiting.extend(inner.vars);
        }
        let vars = from.vars.iter().filter(|var| wanted.contains(&var.name));
        let vars: Vec<_> = vars.cloned().collect();
        let axes = from.axes.iter().filter(|axis| {
            let mut themes = vars.iter().flat_map(|var| var.when.iter());
            themes.any(|(theme, _)| theme.0.contains_key(&axis.name))
        });
        self.axes = Arc::new(axes.cloned().collect());
        self.vars = Arc::new(vars);
    }
}

impl Draft {
    /// Gets the components that uses in a clip need from where they came from.
    fn fetch_components(&mut self, from: &Document) {
        let mut page = None;
        loop {
            let found = self.doc.references();
            let missing = found.components.iter().find_map(|of| {
                let is_here = of.library.is_some() || self.doc.layer(of.id).is_some();
                let layer = from.layer(of.id).filter(|_| !is_here)?;
                is_component_or_set(layer).then_some(layer.id)
            });
            let Some(id) = missing else { return };
            // One that is in another component comes with that.
            let around = from.above(id).filter(|layer| is_component_or_set(layer));
            let id = around.last().map_or(id, |layer| layer.id);
            let page = *page.get_or_insert_with(|| self.add_page(COMPONENTS, None));
            if self.doc.layer(id).is_some() {
                return;
            }
            self.doc.take_in(from, id, page);
        }
    }

    /// Puts in what was taken out of this or another design, in the order it
    /// was in there. Layers keep their IDs where those are free. Uses of
    /// components that aren't here become plain layers that look the same,
    /// and variables that are here already keep the value they have here.
    ///
    /// # Errors
    ///
    /// Says why it can't go there.
    pub fn paste(&mut self, clip: &Document, into: &Path, at: At) -> Result<Vec<Id>, EditError> {
        self.can_hold(into)?;
        let index = self.index(into, at)?;
        let Some(page) = clip.pages().first() else {
            return Ok(Vec::new());
        };
        let tops = clip.children(&page.id.into()).to_vec();
        for top in &tops {
            let deepest = clip.subtree(*top).len().min(zoba_file::DEEPEST);
            self.fits(into, deepest.min(clip.height_of(*top)))?;
        }
        let mut settle = Settle::default();
        let mut new = Vec::new();
        for (count, top) in tops.iter().enumerate() {
            let id = self.arrive(clip, *top, into, &mut settle.layers);
            self.doc.attach(id, into, index + count);
            new.push(id);
        }
        self.settle(clip, &new, settle)?;
        // In the design it came from, whoever took a screen out can put it back.
        if clip.id() != self.doc.id() {
            let layers = new.iter().flat_map(|id| self.doc.subtree(*id));
            let layers: Vec<Id> = layers.map(|layer| layer.id).collect();
            self.unlink_strangers(layers);
        }
        self.named = None;
        for id in &new {
            self.check_loops(*id)?;
        }
        Ok(new)
    }

    /// Whether a component of a clip is in this design too.
    fn is_here(&self, clip: &Document, id: Id) -> bool {
        clip.id() == self.doc.id() && self.is_reusable(id)
    }

    /// Whether everything a use shows will be in this design.
    fn can_show(&self, clip: &Document, layer: &zoba_file::Layer) -> bool {
        let page = clip.pages().first().map(|page| page.id);
        let mut found = References::default();
        for key in [Key::Of, Key::Set, Key::Override] {
            if let Some(value) = layer.get(key) {
                value.map_refs(&mut found);
            }
        }
        let own = of(layer);
        found.components.iter().all(|other| {
            let is_there = clip.layer(other.id).is_some() || other.library.is_some();
            other.library.is_some()
                || self.is_here(clip, other.id)
                || (clip.page_of(other.id) == page && page.is_some())
                // What only looks like a component stays as it is.
                || (!is_there && own != Some(other))
        })
    }

    /// Puts copies of a layer and everything in it in the map. The caller
    /// lists the outermost one.
    fn arrive(&mut self, clip: &Document, id: Id, parent: &Path, ids: &mut HashMap<Id, Id>) -> Id {
        let Some(layer) = clip.layer(id) else {
            return id;
        };
        let doc = &self.doc;
        if is_component_or_set(layer) && self.is_here(clip, id) {
            // There is one already, so this is one more use of it.
            let mut made = Self::use_of(Component { doc: clip, layer });
            made.id = self.ids.next(|id| doc.knows(id) || clip.knows(id));
            made.parent = parent.clone();
            let new = made.id;
            self.doc.put(made);
            return new;
        }
        if layer.kind == Kind::Use
            && !self.can_show(clip, layer)
            && let Some(part) = expand(clip, id)
        {
            return self.flatten(clip, &part, parent);
        }
        let new = if doc.knows(id) {
            self.ids.next(|id| doc.knows(id) || clip.knows(id))
        } else {
            id
        };
        ids.insert(id, new);
        let mut layer = (**layer).clone();
        layer.id = new;
        layer.parent = parent.clone();
        self.doc.put(layer);
        let own = Path::from(id);
        let lists: Vec<(Path, Vec<Id>)> = std::iter::once((&own, clip.children(&own)))
            .chain(clip.filled(id).map(|(path, ids)| (path, &**ids)))
            .map(|(path, ids)| (path.clone(), ids.to_vec()))
            .collect();
        for (path, children) in lists {
            let inside = path.steps()[1..]
                .iter()
                .fold(Path::from(new), |path, step| path.join(*step));
            let children = children
                .into_iter()
                .map(|child| self.arrive(clip, child, &inside, ids))
                .collect();
            self.doc.list(&inside, children);
        }
        new
    }

    /// Brings in what new layers refer to, and points them at it.
    fn settle(&mut self, clip: &Document, new: &[Id], mut settle: Settle) -> Result<(), EditError> {
        let layers: Vec<_> = new.iter().flat_map(|id| self.doc.subtree(*id)).collect();
        let mut found = References::default();
        for layer in &layers {
            layer.map_refs(&mut found);
        }
        // Variables that are only needed by other variables come as well.
        let mut all = Document::new("", clip.id(), clip.id());
        all.fetch_vars(clip, &found);
        for var in all.vars.iter() {
            let mut inner = References::default();
            for value in std::iter::once(&var.value).chain(var.when.iter().map(|(_, value)| value))
            {
                value.map_refs(&mut inner);
            }
            found.vars.extend(inner.vars);
        }
        self.bring_libraries(clip, &found, &mut settle)?;
        for var in all.vars.iter() {
            if self.doc.var(&var.name).is_none() {
                let changed = {
                    let mut var = (**var).clone();
                    if let Some(value) = var.value.map_refs(&mut settle) {
                        var.value = value;
                    }
                    for (_, value) in &mut var.when {
                        if let Some(new) = value.map_refs(&mut settle) {
                            *value = new;
                        }
                    }
                    var
                };
                self.put_var(changed);
            }
        }
        for axis in all.axes.iter() {
            let axes = Arc::make_mut(&mut self.doc.axes);
            match axes.iter_mut().find(|own| own.name == axis.name) {
                None => axes.push(axis.clone()),
                Some(own) => {
                    for value in &axis.values {
                        if !own.values.contains(value) {
                            own.values.push(value.clone());
                        }
                    }
                }
            }
        }
        for id in &found.assets {
            if let Some(asset) = clip.asset(id) {
                let here = self.add_asset((**asset).clone());
                if here != *id {
                    settle.assets.insert(id.clone(), here);
                }
            }
        }
        for layer in layers {
            let mut changed = layer.map_refs(&mut settle);
            let moved = |path: &Path| {
                let first = settle.layers.get(&path.first())?;
                let rest = path.steps()[1..].iter();
                Some(rest.fold(Path::from(*first), |path, step| path.join(*step)))
            };
            if let Some(path) = replaces(&layer).and_then(moved) {
                let layer = changed.get_or_insert_with(|| (*layer).clone());
                layer.set(Key::Replaces, Value::Path(path));
            }
            if let Some(Value::PropDefs(props)) = layer.get(Key::Props) {
                let props = props.0.iter().map(|(name, def)| {
                    let layer = moved(&def.layer).unwrap_or_else(|| def.layer.clone());
                    (
                        name.clone(),
                        PropDef {
                            layer,
                            key: def.key,
                        },
                    )
                });
                let props = PropDefs(props.collect()).into();
                let layer = changed.get_or_insert_with(|| (*layer).clone());
                layer.set(Key::Props, Value::PropDefs(props));
            }
            if let Some(layer) = changed {
                self.doc.put(layer);
            }
        }
        Ok(())
    }

    /// Uses the libraries that new layers need.
    fn bring_libraries(
        &mut self,
        clip: &Document,
        found: &References,
        settle: &mut Settle,
    ) -> Result<(), EditError> {
        let vars = found
            .vars
            .iter()
            .filter_map(|name| Some(library_of(name)?.0));
        let components = found.components.iter().filter_map(|of| {
            let name: &str = of.library.as_ref()?;
            Some(library_of(name).map_or(name, |(library, _)| library))
        });
        let used: HashSet<&str> = vars.chain(components).collect();
        let mut linked = (*self.doc.linked).clone();
        for library in clip.libraries() {
            if !used.contains(&*library.name) {
                continue;
            }
            let here = self.doc.libraries().iter();
            let same = here
                .clone()
                .find(|own| own.file == library.file)
                .map(|own| own.name.clone());
            let is_taken = |name: &str| here.clone().any(|own| &*own.name == name);
            let name = same.clone().unwrap_or_else(|| {
                let mut name = library.name.to_string();
                let mut count = 2;
                while is_taken(&name) {
                    name = format!("{}-{count}", library.name);
                    count += 1;
                }
                name.into()
            });
            if name != library.name {
                settle.libraries.insert(library.name.clone(), name.clone());
            }
            if same.is_none() {
                self.add_library(&name, &library.file)?;
                if let Some(doc) = clip.linked().get(&library.name) {
                    linked.insert(name, Arc::clone(doc));
                }
            }
        }
        self.link(linked.into());
        Ok(())
    }
}

#[cfg(test)]
#[path = "clip_tests.rs"]
mod tests;
