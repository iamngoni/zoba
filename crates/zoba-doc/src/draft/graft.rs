//
//  Zoba
//  graft.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Copies of layers, and uses turned into plain layers.

use std::{collections::HashMap, sync::Arc};

use serde_json::{Value as Json, json};
use zoba_file::{
    Asset, AssetId, Id, JsonMap, Key, Kind, Layer, Name, Overrides, Path, PropDef, PropDefs, Ref,
    Refs, Value,
};

use super::{At, Draft, Users};
use crate::{
    Component, Document, EditError, Part, Why,
    document::{of, variant_of},
    expand::{OWN, apply, changes, replaces, unshare},
};

/// Keys that only mean something on a component.
const REUSE: &[Key] = &[Key::Component, Key::Props, Key::Variants, Key::Variant];

/// What becomes of components inside a layer that is copied.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Nested {
    /// Uses of them, so there is still only one of each.
    Uses,
    /// Plain layers.
    Plain,
    /// Components of their own.
    Keep,
}

/// Points what a library's layers refer to at the library.
struct Bring<'a> {
    from: &'a Document,
    library: Name,
    assets: Vec<Arc<Asset>>,
}

impl Refs for Bring<'_> {
    fn var(&mut self, name: &Name) -> Option<Name> {
        let known = self.from.var(name).is_some()
            || name
                .split_once(':')
                .is_some_and(|(library, _)| self.from.linked().contains_key(library));
        known.then(|| format!("{}:{name}", self.library).into())
    }

    fn asset(&mut self, id: &AssetId) -> Option<AssetId> {
        self.assets.extend(self.from.asset(id).cloned());
        None
    }

    fn component(&mut self, of: &Ref) -> Option<Ref> {
        self.from.component(of)?;
        let library = of.library.as_ref().map_or_else(
            || self.library.clone(),
            |inner| format!("{}:{inner}", self.library).into(),
        );
        Some(Ref {
            library: Some(library),
            id: of.id,
        })
    }
}

/// Takes what is to be different inside a copy out of its changes. IDs of what
/// was copied become those of the copies.
fn take_overrides(changes: &mut JsonMap, ids: &HashMap<Id, Id>) -> Option<Json> {
    let name = changes
        .keys()
        .find(|name| *name == "override" || zoba_file::alias(name) == Some("override"))?
        .clone();
    let inside = changes.shift_remove(&name)?;
    let Json::Object(inside) = inside else {
        return Some(inside);
    };
    let renamed = inside.into_iter().map(|(name, keys)| {
        let path = name.parse::<Path>().ok();
        let new = path.and_then(|path| {
            let first = Path::from(*ids.get(&path.first())?);
            let rest = path.steps()[1..].iter();
            Some(rest.fold(first, |path, step| path.join(*step)))
        });
        (new.map_or(name, |path| path.to_string()), keys)
    });
    Some(Json::Object(renamed.collect()))
}

impl Document {
    /// How many layers deep a layer goes, counting itself.
    pub(super) fn height_of(&self, id: Id) -> usize {
        let mut deepest = 0;
        self.walk_in(id, &mut |_, depth| {
            deepest = deepest.max(depth + 1);
            true
        });
        deepest + 1
    }
}

impl Draft {
    /// Copies a layer with everything in it. Copying a component makes a use
    /// of it, unless `changes` says `component: true`. Copying a part of a
    /// use gives plain layers that look like it. `override` in `changes` is
    /// for the layers inside, by their name or by the ID of the one that was
    /// copied.
    ///
    /// # Errors
    ///
    /// Says why it can't go there, or which change can't be made.
    pub fn copy(
        &mut self,
        from: &Path,
        into: &Path,
        at: At,
        changes: &JsonMap,
    ) -> Result<Id, EditError> {
        self.can_hold(into)?;
        let index = self.index(into, at)?;
        let mut changes = changes.clone();
        let mut inside = None;
        let id = match from.as_id() {
            Some(id) if self.doc.page(id).is_some() => {
                return Err(EditError::new(
                    Why::Place,
                    "that is a page. To copy it, use `copyPage`",
                ));
            }
            Some(id) => {
                let layer = self.layer(id)?.clone();
                self.fits(
                    into,
                    self.doc
                        .subtree(id)
                        .len()
                        .min(zoba_file::DEEPEST)
                        .min(self.doc.height_of(id)),
                )?;
                // A new variant starts as a copy of another, in the same set.
                let keeps = changes
                    .get("component")
                    .is_some_and(|component| *component == json!(true))
                    || (self.doc.variant_set(&layer).is_some() && layer.parent == *into);
                if self.is_reusable(id) && !keeps {
                    let mut made = Self::use_of(Component {
                        doc: &self.doc,
                        layer: self
                            .doc
                            .layer(id)
                            .ok_or_else(|| EditError::not_found("it isn't there"))?,
                    });
                    let doc = &self.doc;
                    let new = self.ids.next(|id| doc.knows(id));
                    made.id = new;
                    self.doc.put(made);
                    new
                } else {
                    changes.shift_remove("component");
                    if keeps {
                        changes.insert("component".into(), json!(true));
                        self.named = None;
                    }
                    let home = self.doc.clone();
                    let nested = if keeps { Nested::Keep } else { Nested::Uses };
                    let (id, ids) = self.graft(&home, &home, &layer, None, nested)?;
                    if layer.kind != Kind::Use {
                        inside = take_overrides(&mut changes, &ids);
                    }
                    id
                }
            }
            None => {
                let home = self.doc.clone();
                let whole = crate::expand(&home, from.first());
                let part = whole.as_ref().and_then(|whole| whole.find(from));
                let Some(part) = part else {
                    self.part(from)?;
                    return Err(EditError::not_found(format!("{from} isn't there")));
                };
                inside = take_overrides(&mut changes, &HashMap::new());
                self.flatten(&home, part, into)
            }
        };
        self.doc.attach(id, into, index);
        if let Some(from) = from.as_id() {
            self.link_copies(&[(from, id)]);
        }
        // It stands in for a part only in the use it was made for.
        self.change(id, |layer| {
            layer.remove(Key::Replaces);
        })?;
        if !changes.is_empty() {
            self.update(&id.into(), &changes)?;
        }
        if let Some(inside) = inside {
            self.set_parts(&id.into(), &inside)?;
        }
        self.check_loops(id)?;
        Ok(id)
    }

    /// Copies a page with everything on it. Components on it become uses.
    ///
    /// # Errors
    ///
    /// Says when the page isn't there.
    pub fn copy_page(&mut self, page: Id, name: Option<&str>) -> Result<Id, EditError> {
        let from = self
            .doc
            .page(page)
            .cloned()
            .ok_or_else(|| EditError::not_found(format!("there is no page {page}")))?;
        let at = self
            .doc
            .pages()
            .iter()
            .position(|other| other.id == page)
            .map_or(usize::MAX, |at| at + 1);
        let name = name.map_or_else(|| format!("{} copy", from.name), ToOwned::to_owned);
        let new = self.add_page(&name, Some(at));
        let mut to = from;
        to.id = new;
        to.name = name.into();
        self.put_page(to);
        let mut copies = Vec::new();
        for child in self.doc.children(&page.into()).to_vec() {
            let copy = self.copy(&child.into(), &new.into(), At::End, &JsonMap::new())?;
            copies.push((child, copy));
        }
        self.link_copies(&copies);
        Ok(new)
    }

    /// Puts copies of a layer and everything inside it in the map, with new
    /// IDs. The caller lists the outermost one, whose ID can be given. `home`
    /// is this file as it was before, and `from` is that or a library.
    fn graft(
        &mut self,
        home: &Document,
        from: &Document,
        root: &Layer,
        root_id: Option<Id>,
        nested: Nested,
    ) -> Result<(Id, HashMap<Id, Id>), EditError> {
        let library = if std::ptr::eq(from, home) {
            None
        } else {
            home.name_for(from)
        };
        let turns = |layer: &Layer| {
            nested == Nested::Uses && layer.id != root.id && super::is_component_or_set(layer)
        };
        let mut layers = vec![
            from.layer(root.id)
                .cloned()
                .ok_or_else(|| EditError::not_found(format!("{} isn't there", root.id)))?,
        ];
        from.walk_in(root.id, &mut |layer, _| {
            layers.push(Arc::clone(layer));
            !turns(layer)
        });
        let mut ids: HashMap<Id, Id> = HashMap::with_capacity(layers.len());
        for layer in &layers {
            let doc = &self.doc;
            let id = match root_id.filter(|_| layer.id == root.id) {
                Some(id) => id,
                // The maker never gives the same ID twice in one draft, but
                // these aren't in the design yet.
                None => self
                    .ids
                    .next(|id| doc.knows(id) || ids.values().any(|taken| *taken == id)),
            };
            ids.insert(layer.id, id);
        }
        let moved = |path: &Path| -> Option<Path> {
            let first = ids.get(&path.first())?;
            Some(
                path.steps()[1..]
                    .iter()
                    .fold(Path::from(*first), |path, step| path.join(*step)),
            )
        };
        let mut bring = library.map(|library| Bring {
            from,
            library,
            assets: Vec::new(),
        });
        for old in &layers {
            let mut layer = if turns(old) {
                Self::use_of(Component {
                    doc: from,
                    layer: old,
                })
            } else {
                (**old).clone()
            };
            if let Some(changed) = bring.as_mut().and_then(|bring| layer.map_refs(bring)) {
                layer = changed;
            }
            if bring.is_some() {
                // The screens of a library aren't in this design.
                super::links::unlink(&mut layer, |_| false);
            }
            layer.id = ids[&old.id];
            if let Some(parent) = moved(&old.parent) {
                layer.parent = parent;
            }
            if let Some(path) = replaces(&layer).and_then(&moved) {
                layer.set(Key::Replaces, Value::Path(path));
            }
            if nested == Nested::Plain || (nested == Nested::Uses && old.id == root.id) {
                // On a use, the variant says which one to show.
                let is_use = layer.kind == Kind::Use;
                for key in REUSE.iter().filter(|key| !is_use || **key != Key::Variant) {
                    layer.remove(*key);
                }
            }
            if let Some(Value::PropDefs(props)) = layer.get(Key::Props) {
                let props = props
                    .0
                    .iter()
                    .map(|(name, def)| {
                        (
                            name.clone(),
                            PropDef {
                                layer: moved(&def.layer).unwrap_or_else(|| def.layer.clone()),
                                key: def.key,
                            },
                        )
                    })
                    .collect();
                layer.set(Key::Props, Value::PropDefs(PropDefs(props).into()));
            }
            self.doc.put(layer);
            if turns(old) {
                continue;
            }
            let own = Path::from(old.id);
            let lists = std::iter::once((&own, from.children(&own)))
                .chain(from.filled(old.id).map(|(path, ids)| (path, &**ids)));
            for (parent, children) in lists.filter(|(_, children)| !children.is_empty()) {
                if let Some(parent) = moved(parent) {
                    let children = children
                        .iter()
                        .filter_map(|child| ids.get(child).copied())
                        .collect();
                    self.doc.list(&parent, children);
                }
            }
        }
        for asset in bring.into_iter().flat_map(|bring| bring.assets) {
            self.add_asset((*asset).clone());
        }
        Ok((ids[&root.id], ids))
    }

    /// Turns what is shown into plain layers of this file. The caller lists
    /// the outermost one.
    pub(super) fn flatten(&mut self, home: &Document, part: &Part<'_>, parent: &Path) -> Id {
        let doc = &self.doc;
        let id = self.ids.next(|id| doc.knows(id));
        let mut layer = Layer::new(id, parent.clone(), part.layer.kind.clone());
        let mut assets = Vec::new();
        for (key, value) in part
            .layer
            .props()
            .iter()
            .filter(|(key, _)| !REUSE.contains(key) && !OWN.contains(key) && *key != Key::Slot)
        {
            let from = part.doc_for(key);
            let library = if std::ptr::eq(from, home) {
                None
            } else {
                home.name_for(from)
            };
            if library.is_some() && matches!(value, Value::Go(go) if go.screen().is_some()) {
                continue;
            }
            let brought = library.and_then(|library| {
                let mut bring = Bring {
                    from,
                    library,
                    assets: Vec::new(),
                };
                let value = value.map_refs(&mut bring);
                assets.append(&mut bring.assets);
                value
            });
            layer.set(key, brought.unwrap_or_else(|| value.clone()));
        }
        self.doc.put(layer);
        for asset in assets {
            self.add_asset((*asset).clone());
        }
        let inside = Path::from(id);
        let children: Vec<Id> = part
            .children
            .iter()
            .map(|child| self.flatten(home, child, &inside))
            .collect();
        self.doc.list(&inside, children);
        id
    }

    /// Turns a use into plain layers that look the same. Uses inside it stay
    /// uses.
    ///
    /// # Errors
    ///
    /// Says when the layer isn't a use, or its component is missing.
    pub fn detach(&mut self, path: &Path) -> Result<(), EditError> {
        let Some(id) = path.as_id() else {
            return Err(EditError::new(
                Why::Place,
                format!(
                    "{} is part of a component. Detach the use around it first",
                    self.called(path)
                ),
            ));
        };
        if self.layer(id)?.kind != Kind::Use {
            return Err(EditError::new(
                Why::Place,
                format!("{} isn't a use of a component", self.called(path)),
            ));
        }
        // A component can itself be a use, which leaves a use of that one.
        for _ in 0..crate::expand::DEEPEST {
            if self.layer(id)?.kind != Kind::Use {
                break;
            }
            self.detach_once(id)?;
        }
        Ok(())
    }

    /// Detaches whatever in a layer shows a component: the layer itself, or
    /// uses it swaps in for parts.
    pub(super) fn detach_from(&mut self, user: Id, component: Id) -> Result<(), EditError> {
        let set = self
            .doc
            .layer(component)
            .and_then(|layer| self.doc.variant_set(layer))
            .map(|set| set.id);
        let shows = |layer: &Layer| {
            of(layer).is_some_and(|of| {
                of.library.is_none() && (of.id == component || Some(of.id) == set)
            })
        };
        let Some(layer) = self.doc.layer(user) else {
            return Ok(());
        };
        if shows(layer) {
            return self.detach_once(user);
        }
        // The component is swapped in deeper down, so everything around it
        // has to come apart too.
        self.detach_once(user)?;
        for inner in self
            .doc
            .subtree(user)
            .iter()
            .map(|layer| layer.id)
            .collect::<Vec<_>>()
        {
            if self.doc.uses_of(component).contains(&inner) {
                self.detach_from(inner, component)?;
            }
        }
        Ok(())
    }

    fn detach_once(&mut self, id: Id) -> Result<(), EditError> {
        let home = self.doc.clone();
        let user = home
            .layer(id)
            .cloned()
            .ok_or_else(|| EditError::not_found(format!("{id} isn't there")))?;
        let of = of(&user).cloned().ok_or_else(|| {
            EditError::not_found(format!("{} has no component", self.called(&id.into())))
        })?;
        let Some(shown) = home.shown_by(&of, variant_of(&user)) else {
            return Err(EditError::not_found(format!(
                "the component of {} isn't here, so there is nothing to turn it into",
                self.called(&id.into())
            )));
        };
        let changes = changes(&user, &home, &of, shown, &mut Vec::new());
        let own = Path::from(id);
        let filling: Vec<Id> = home.children(&own).to_vec();
        let filled: Vec<(Path, Vec<Id>)> = home
            .filled(id)
            .map(|(path, ids)| (path.clone(), ids.to_vec()))
            .collect();
        self.doc.list(&own, Vec::new());
        for (slot, _) in &filled {
            self.doc.list(slot, Vec::new());
        }

        let (_, ids) = self.graft(&home, shown.doc, shown.layer, Some(id), Nested::Plain)?;
        let mut layer = self.layer(id)?.clone();
        unshare(&mut layer, shown);
        layer.parent = user.parent.clone();
        if let Some(props) = changes.get(&Path::from(shown.layer.id)) {
            for (key, value) in props.iter() {
                apply(&mut layer, key, value);
            }
        }
        for (key, value) in user
            .props()
            .iter()
            .filter(|(key, _)| !OWN.contains(key) || *key == Key::Replaces)
        {
            apply(&mut layer, key, value);
        }
        layer.extra.clone_from(&user.extra);
        // When the component is itself a use, this becomes a use of the same
        // thing, and changes to what is inside that stay changes.
        let still_use = layer.kind == Kind::Use;
        if still_use {
            let inside = changes
                .iter()
                .filter(|(path, _)| !ids.contains_key(&path.first()))
                .map(|(path, props)| (path.clone(), props.clone()))
                .collect();
            apply(
                &mut layer,
                Key::Override,
                &Value::Overrides(Overrides(inside).into()),
            );
        }
        self.doc.put(layer);

        for (path, props) in &changes {
            let target = ids
                .get(&path.first())
                .filter(|_| path.first() != shown.layer.id);
            let Some(layer) = target.and_then(|target| self.doc.layer(*target)) else {
                continue;
            };
            let mut layer = (**layer).clone();
            match path.inner() {
                None => {
                    for (key, value) in props.iter() {
                        apply(&mut layer, key, value);
                    }
                }
                Some(inner) => apply(
                    &mut layer,
                    Key::Override,
                    &Value::Overrides(Overrides([(inner, props.clone())].into()).into()),
                ),
            }
            self.doc.put(layer);
        }

        let own = &own;
        let moved = |inner: &Path| match ids.get(&inner.first()) {
            Some(first) => Some(
                inner.steps()[1..]
                    .iter()
                    .fold(Path::from(*first), |path, step| path.join(*step)),
            ),
            None => still_use.then(|| own.join_all(inner)),
        };
        self.refill_after(id, &filling, &filled, moved)
    }

    /// Puts what a use had in its slots, and what stood in for its parts,
    /// into the layers it became. `moved` says where each part is now.
    fn refill_after(
        &mut self,
        id: Id,
        filling: &[Id],
        filled: &[(Path, Vec<Id>)],
        moved: impl Fn(&Path) -> Option<Path>,
    ) -> Result<(), EditError> {
        let own = Path::from(id);
        let stands_in =
            |doc: &Document, child: Id| doc.layer(child).and_then(|layer| replaces(layer)).cloned();
        let mut slots: Vec<(Path, Vec<Id>)> = vec![(
            own.clone(),
            filling
                .iter()
                .copied()
                .filter(|child| stands_in(&self.doc, *child).is_none())
                .collect(),
        )];
        for (slot, children) in filled {
            if let Some(slot) = slot.inner().as_ref().and_then(&moved) {
                slots.push((slot, children.clone()));
            } else {
                self.drop_unlisted(children);
            }
        }
        for (slot, children) in slots
            .into_iter()
            .filter(|(_, children)| !children.is_empty())
        {
            for old in self.doc.children(&slot).to_vec() {
                self.doc.cut(old);
            }
            if self.doc.has_room(&slot) {
                for child in children {
                    self.doc.attach(child, &slot, usize::MAX);
                }
            } else {
                self.drop_unlisted(&children);
            }
        }
        for child in filling {
            let Some(path) = stands_in(&self.doc, *child) else {
                continue;
            };
            let target = path.inner().as_ref().and_then(&moved);
            let Some(target) = target.filter(|target| self.doc.layer(target.first()).is_some())
            else {
                self.drop_unlisted(&[*child]);
                continue;
            };
            if let Some(part) = target.as_id() {
                let Some(parent) = self.doc.layer(part).map(|layer| layer.parent.clone()) else {
                    continue;
                };
                let at = self
                    .doc
                    .children(&parent)
                    .iter()
                    .position(|other| *other == part)
                    .unwrap_or(usize::MAX);
                self.doc.cut(part);
                self.doc.attach(*child, &parent, at);
                self.change(*child, |layer| {
                    layer.remove(Key::Replaces);
                })?;
            } else {
                self.doc.attach(*child, &target.first().into(), usize::MAX);
                self.change(*child, |layer| {
                    layer.set(Key::Replaces, Value::Path(target.clone()));
                })?;
            }
        }
        Ok(())
    }

    /// Removes layers that are on no list any more.
    fn drop_unlisted(&mut self, ids: &[Id]) {
        for id in ids {
            self.doc.cut(*id);
        }
    }

    /// Removes every use of a library's components, or turns them into plain
    /// layers.
    pub(super) fn let_go_of_library(
        &mut self,
        library: &str,
        users: Users,
    ) -> Result<(), EditError> {
        let from_it = |of: &Ref| {
            of.library.as_ref().is_some_and(|name| {
                **name == *library
                    || name
                        .strip_prefix(library)
                        .is_some_and(|rest| rest.starts_with(':'))
            })
        };
        loop {
            let found: Vec<Id> = self
                .doc
                .layers()
                .filter(|layer| of(layer).is_some_and(from_it))
                .map(|layer| layer.id)
                .collect();
            let Some(first) = found.first() else {
                return Ok(());
            };
            match users {
                Users::Refuse => {
                    let count = found.len();
                    return Err(EditError::new(
                        Why::InUse,
                        format!(
                            "{count} {} from the library `{library}`, so it wasn't removed. Say `uses: \"detach\"` to turn them into plain layers, or `uses: \"remove\"`",
                            if count == 1 { "layer is" } else { "layers are" }
                        ),
                    ));
                }
                Users::Detach => self.detach_once(*first)?,
                Users::Remove => self.remove(&(*first).into(), users)?,
            }
        }
    }
}
