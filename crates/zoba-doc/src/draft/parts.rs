//
//  Zoba
//  parts.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Changes to what a use of a component shows.
//!
//! The component's own layers stay as they are. What a use changes is
//! written on the use: under the part's name when the component gives it one,
//! or else as an override for that part. A slot is filled with layers of its
//! own, and a part can be stood in for by one.

use std::{collections::BTreeSet, sync::Arc};

use serde_json::{Value as Json, json};
use zoba_file::{
    Expected, Id, JsonMap, Key, Kind, Layer, LayoutMode, Name, Overrides, Path, PropDef, PropDefs,
    SetValues, Theme, Value,
};

use super::{Draft, Users, is_component_or_set};
use crate::{
    Component, EditError, Part, Spec, Why,
    document::{axes_of, of, variant_of},
    expand::{OWN, UNSHARED, expand, props_of, replaces},
    loose::{self, Setting},
    names::{a, did_you_mean},
};

/// Keys that belong to the component and can't be changed from a use of it.
const FIXED: &[Key] = &[
    Key::Component,
    Key::Props,
    Key::Slot,
    Key::Variants,
    Key::Replaces,
];

/// A part, for finding the same one after its component changes.
struct Known {
    path: Path,
    name: String,
    kind: Kind,
}

/// The key people mean when they name a layer and give it a value.
fn main_key(kind: &Kind) -> Key {
    match kind {
        Kind::Text | Kind::Note => Key::Text,
        Kind::Icon => Key::Icon,
        Kind::Use => Key::Of,
        Kind::Web => Key::Url,
        _ => Key::Fill,
    }
}

impl Draft {
    /// A layer as it is shown, or one part of a use.
    ///
    /// # Errors
    ///
    /// Lists the parts there are when this one isn't.
    pub fn part(&self, path: &Path) -> Result<Part<'_>, EditError> {
        let id = path.first();
        let layer = self.layer(id)?;
        let gone = || EditError::not_found(format!("{id} isn't there"));
        let whole = expand(&self.doc, id).ok_or_else(gone)?;
        if path.as_id().is_some() {
            return Ok(whole);
        }
        if layer.kind != Kind::Use {
            return Err(EditError::not_found(format!(
                "{} isn't a use of a component, so it has no parts. Use the ID of the layer inside it",
                self.called(&id.into())
            )));
        }
        whole.find(path).cloned().ok_or_else(|| {
            let wanted = path.inner().map_or_default(|inner| inner.to_string());
            EditError::not_found(format!(
                "{} has no part `{wanted}`. Its parts: {}",
                self.called(&id.into()),
                listed(&whole)
            ))
        })
    }

    /// What a part is, taking one that shows a component as a use.
    fn part_kind(&self, path: &Path) -> Result<Kind, EditError> {
        let part = self.part(path)?;
        Ok(if part.of.is_some() {
            Kind::Use
        } else {
            part.layer.kind.clone()
        })
    }

    /// The part of a use with a name, or the path of one from the use in.
    pub(super) fn part_named(&self, user: &Path, wanted: &str) -> Result<Path, EditError> {
        let whole = self.part(user)?;
        let wanted = wanted.trim();
        if let Ok(inner) = wanted.parse::<Path>() {
            let path = user.join_all(&inner);
            if whole.find(&path).is_some() {
                return Ok(path);
            }
            // A layer that is there itself needs no way through a use.
            if whole.find(&inner).is_some() {
                return Ok(inner);
            }
            // The component's own outermost layer is the use itself.
            if whole
                .shows
                .iter()
                .any(|shown| inner.as_id() == Some(shown.layer.id))
            {
                return Ok(user.clone());
            }
        }
        let found = named_in(&whole, wanted);
        match found.as_slice() {
            [part] => Ok(part.path.clone()),
            [] => {
                let mut names: Vec<String> = Vec::new();
                whole.walk(&mut |part| names.push(part.layer.name().to_owned()));
                let hint = did_you_mean(wanted, names.iter().map(String::as_str));
                Err(EditError::not_found(format!(
                    "{} has no part `{wanted}`{} Its parts: {}",
                    self.called(user),
                    ended(hint),
                    listed(&whole)
                )))
            }
            _ => {
                let paths: Vec<String> = found
                    .iter()
                    .filter_map(|part| {
                        crate::expand::join(
                            part.path.steps()
                                [user.steps().len().min(part.path.steps().len() - 1)..]
                                .iter()
                                .copied(),
                        )
                    })
                    .map(|path| path.to_string())
                    .collect();
                Err(EditError::new(
                    Why::Unclear,
                    format!(
                        "{} parts are called \"{wanted}\". Use an ID: {}",
                        found.len(),
                        paths.join(", ")
                    ),
                ))
            }
        }
    }

    /// Whether a use can put layers here, and how they will be placed.
    pub(super) fn slot(&self, into: &Path) -> Result<LayoutMode, EditError> {
        let part = self.part(into)?;
        if !part.layer.kind.holds_layers() {
            return Err(EditError::new(
                Why::Place,
                format!(
                    "{} is {}, which can't hold layers",
                    self.called(into),
                    a(part.layer.kind.name())
                ),
            ));
        }
        let filled = self
            .doc
            .children(into)
            .iter()
            .filter_map(|id| self.doc.layer(*id))
            .any(|layer| replaces(layer).is_none());
        if filled || part.layer.is_on(Key::Slot) || part.children.is_empty() {
            return Ok(part.layer.layout());
        }
        Err(EditError::new(
            Why::Place,
            format!(
                "{} isn't a slot, so this use of the component can't put layers in it. Set `slot: true` on it in the component, or `detach` this use",
                self.called(into)
            ),
        ))
    }

    /// The name a component gives to one key of one of its parts.
    fn prop_for(&self, user: Id, part: &Path, key: Key) -> Option<Name> {
        let layer = self.doc.layer(user)?;
        let shown = self.doc.shown_by(of(layer)?, variant_of(layer))?;
        props_of(shown)
            .0
            .into_iter()
            .find(|(_, def)| def.layer == *part && def.key == key)
            .map(|(name, _)| name)
    }

    /// The name a component gives to a key of its outermost layer, for a use
    /// that shows it.
    pub(super) fn name_on_use(&self, user: Id, key: Key) -> Option<Name> {
        if OWN.contains(&key) || UNSHARED.contains(&key) {
            return None;
        }
        let layer = self.doc.layer(user)?;
        let shown = self.doc.shown_by(of(layer)?, variant_of(layer))?;
        self.prop_for(user, &shown.layer.id.into(), key)
    }

    /// Says something for a name of a component's outermost layer. The use
    /// could also say it for itself, but then nobody who goes by the name
    /// could change it any more.
    pub(super) fn set_named(
        &mut self,
        user: Id,
        name: Name,
        key: Key,
        value: Option<Value>,
    ) -> Result<(), EditError> {
        self.change(user, |layer| {
            layer.remove(key);
            let mut set = match layer.get(Key::Set) {
                Some(Value::Set(set)) => (**set).clone(),
                _ => SetValues::default(),
            };
            match value {
                Some(value) => set.0.insert(name, value.to_json()),
                None => set.0.remove(&name),
            };
            layer.set(Key::Set, Value::Set(set.into()));
        })
    }

    pub(super) fn set_part(
        &mut self,
        path: &Path,
        key: Key,
        value: Option<Value>,
    ) -> Result<(), EditError> {
        let kind = self.part_kind(path)?;
        if FIXED.contains(&key) {
            return Err(EditError::new(
                Why::Place,
                format!("`{key}` belongs to the component. Change it there"),
            ));
        }
        if !key.fits(&kind) {
            self.warn(format!(
                "{}: `{key}` does nothing on {}, so it was left out",
                self.called(path),
                a(kind.name())
            ));
            return Ok(());
        }
        let Some(inner) = path.inner() else {
            return Ok(());
        };
        let named = self.prop_for(path.first(), &inner, key);
        self.change(path.first(), |layer| {
            let mut set = match layer.get(Key::Set) {
                Some(Value::Set(set)) => (**set).clone(),
                _ => SetValues::default(),
            };
            let mut overrides = match layer.get(Key::Override) {
                Some(Value::Overrides(all)) => (**all).clone(),
                _ => Overrides::default(),
            };
            let mut props = overrides.0.remove(&inner).unwrap_or_default();
            props.remove(key);
            // Words and runs both say what a text says. The last one set wins.
            if value.is_some() && matches!(key, Key::Text | Key::Runs) {
                props.remove(if key == Key::Text {
                    Key::Runs
                } else {
                    Key::Text
                });
            }
            match (named, value) {
                (Some(name), Some(value)) => {
                    set.0.insert(name, value.to_json());
                }
                (Some(name), None) => {
                    set.0.remove(&name);
                }
                (None, Some(value)) => props.set(key, value),
                (None, None) => {}
            }
            if !props.is_empty() {
                overrides.0.insert(inner, props);
            }
            layer.set(Key::Set, Value::Set(set.into()));
            layer.set(Key::Override, Value::Overrides(overrides.into()));
        })
    }

    /// Takes back what a use changes about its component: all of it, or what
    /// it changes about one part and everything in that. Where the use is
    /// stays as it is.
    ///
    /// # Errors
    ///
    /// Says when the layer isn't a use of a component.
    pub fn reset(&mut self, path: &Path) -> Result<(), EditError> {
        const KEPT: &[Key] = &[
            Key::Name,
            Key::Of,
            Key::Variant,
            Key::Set,
            Key::Override,
            Key::X,
            Key::Y,
            Key::Place,
            Key::Pin,
            Key::Span,
            Key::Replaces,
            Key::Component,
            Key::Props,
            Key::Locked,
            Key::Hidden,
            Key::About,
        ];
        let id = path.first();
        if self.layer(id)?.kind != Kind::Use {
            return Err(EditError::new(
                Why::Place,
                format!(
                    "{} isn't a use of a component, so there is nothing to go back to",
                    self.called(&id.into())
                ),
            ));
        }
        let inner = path.inner();
        let is_in = |part: &Path| inner.as_ref().is_none_or(|inner| part.starts_with(inner));
        let user = self.layer(id)?;
        let named: Vec<Name> = of(user)
            .and_then(|of| self.doc.shown_by(of, variant_of(user)))
            .map_or_else(Vec::new, |shown| {
                let props = props_of(shown).0.into_iter();
                props
                    .filter(|(_, def)| is_in(&def.layer))
                    .map(|(name, _)| name)
                    .collect()
            });
        // Where something that fills a slot or stands in for a part is.
        let spot = |guest: &Layer| match replaces(guest) {
            Some(part) => part.inner(),
            None => guest.parent.inner(),
        };
        let filled = self.doc.filled(id).flat_map(|(_, ids)| ids.iter());
        let guests: Vec<Id> = filled
            .chain(self.doc.children(&id.into()))
            .copied()
            .filter(|guest| {
                let guest = self.doc.layer(*guest);
                guest.is_some_and(|guest| {
                    inner.is_none() || spot(guest).is_some_and(|part| is_in(&part))
                })
            })
            .collect();
        for guest in guests {
            self.remove(&guest.into(), Users::Detach)?;
        }
        self.change(id, |layer| {
            if inner.is_none() {
                for key in Key::ALL.iter().filter(|key| !KEPT.contains(key)) {
                    layer.remove(*key);
                }
            }
            if let Some(Value::Set(set)) = layer.get(Key::Set).cloned() {
                let mut set = (*set).clone();
                set.0
                    .retain(|name, _| inner.is_some() && !named.contains(name));
                layer.set(Key::Set, Value::Set(set.into()));
            }
            if let Some(Value::Overrides(all)) = layer.get(Key::Override).cloned() {
                let mut all = (*all).clone();
                all.0.retain(|part, _| !is_in(part));
                layer.set(Key::Override, Value::Overrides(all.into()));
            }
        })
    }

    /// Sets a key whose value names other things in the design.
    pub(super) fn set_later(
        &mut self,
        id: Id,
        key: Key,
        json: Option<&Json>,
    ) -> Result<(), EditError> {
        let path = Path::from(id);
        match (key, json) {
            (Key::Of, None) => Err(EditError::new(
                Why::Value,
                "a use needs a component. Give `of` one, or `detach` the use",
            )),
            (Key::Of, Some(json)) => {
                let wanted = json
                    .as_str()
                    .ok_or_else(|| Expected::new("a component's name or ID", json))?;
                let (of, variant) = self.component_named(wanted)?;
                let known = self.known_parts(id);
                let was = self.layer(id)?.get(Key::Of).cloned();
                self.change(id, |layer| {
                    layer.set(Key::Of, Value::Ref(of.into()));
                    match variant {
                        Some(variant) => layer.set(Key::Variant, Value::Theme(variant.into())),
                        // The new component has variants of its own, or none.
                        None if was.is_some() => {
                            layer.remove(Key::Variant);
                        }
                        None => {}
                    }
                })?;
                if was.is_some() {
                    self.rekey(id, &known, false)?;
                }
                Ok(())
            }
            (Key::Variant, json) if self.layer(id)?.kind == Kind::Use => {
                let known = self.known_parts(id);
                let variant = json
                    .map(|json| self.variant_wanted(&path, json))
                    .transpose()?;
                self.change(id, |layer| {
                    layer.set(
                        Key::Variant,
                        Value::Theme(variant.unwrap_or_default().into()),
                    );
                })?;
                self.rekey(id, &known, true)
            }
            (Key::Set | Key::Override, None) => self.set(&path, key, None),
            (Key::Set, Some(json)) => self.set_by_name(&path, json),
            (Key::Override, Some(json)) => self.set_parts(&path, json),
            (Key::Props, Some(json)) => self.set_props(id, json),
            (Key::Go, Some(json)) => {
                let go = self.go_wanted(json)?;
                self.set(&path, key, Some(go))
            }
            (Key::Theme, Some(json)) => {
                let theme = self.theme_wanted(json)?;
                self.set(&path, key, Some(Value::Theme(theme.into())))
            }
            (key, json) => {
                let value = json.map(|json| key.read(json)).transpose()?;
                self.set(&path, key, value)
            }
        }
    }

    /// The same for a use inside a component, seen through a use of that.
    pub(super) fn set_later_on_part(
        &mut self,
        path: &Path,
        key: Key,
        json: Option<&Json>,
    ) -> Result<(), EditError> {
        match (key, json) {
            (Key::Set | Key::Override, None) => {
                let start = path.inner();
                self.change(path.first(), |layer| {
                    if let (Some(start), Some(Value::Overrides(all))) =
                        (start, layer.get(Key::Override).cloned())
                    {
                        let mut all = (*all).clone();
                        all.0
                            .retain(|path, _| *path == start || !path.starts_with(&start));
                        layer.set(Key::Override, Value::Overrides(all.into()));
                    }
                })
            }
            (Key::Set, Some(json)) => self.set_by_name(path, json),
            (Key::Override, Some(json)) => self.set_parts(path, json),
            (Key::Of, Some(json)) => {
                let wanted = json
                    .as_str()
                    .ok_or_else(|| Expected::new("a component's name or ID", json))?;
                let (of, variant) = self.component_named(wanted)?;
                self.set_part(path, Key::Of, Some(Value::Ref(of.into())))?;
                self.set_part(
                    path,
                    Key::Variant,
                    variant.map(|variant| Value::Theme(variant.into())),
                )
            }
            (Key::Variant, Some(json)) => {
                let variant = self.variant_wanted(path, json)?;
                self.set_part(path, Key::Variant, Some(Value::Theme(variant.into())))
            }
            (Key::Go, Some(json)) => {
                let go = self.go_wanted(json)?;
                self.set_part(path, key, Some(go))
            }
            (Key::Theme, Some(json)) => {
                let theme = self.theme_wanted(json)?;
                self.set_part(path, key, Some(Value::Theme(theme.into())))
            }
            (key, json) => {
                let value = json.map(|json| key.read(json)).transpose()?;
                self.set_part(path, key, value)
            }
        }
    }

    /// Sets a component's named parts on a use of it.
    fn set_by_name(&mut self, user: &Path, json: &Json) -> Result<(), EditError> {
        let map = json
            .as_object()
            .ok_or_else(|| Expected::new("an object such as {\"label\":\"Rent\"}", json))?;
        for (name, json) in map {
            let (target, key) = self.named_target(user, name)?;
            if json.is_null() {
                self.clear_named(user, name, &target, key)?;
                continue;
            }
            let value = self.value_for(&target, name, key, json)?;
            if target == *user {
                // The use's own keys are for its outermost layer, but the
                // name is what the component promises to keep.
                match user.as_id() {
                    Some(id) => self.set_named(id, name.as_str().into(), key, Some(value))?,
                    None => self.set_part(user, key, Some(value))?,
                }
            } else {
                self.set(&target, key, Some(value))?;
            }
        }
        Ok(())
    }

    /// The part and key that a name stands for in the component of a use.
    fn named_target(&self, user: &Path, name: &str) -> Result<(Path, Key), EditError> {
        let part = self.part(user)?;
        let Some(shown) = part.shows.first().copied() else {
            return Err(EditError::not_found(format!(
                "{} has no component to set parts of",
                self.called(user)
            )));
        };
        let props = props_of(shown);
        if let Some(PropDef { layer, key }) = props.get(name) {
            let is_root = layer.as_id() == Some(shown.layer.id);
            return Ok((
                if is_root {
                    user.clone()
                } else {
                    user.join_all(layer)
                },
                *key,
            ));
        }
        // Naming the layer itself is just as clear.
        if let Ok(target) = self.part_named(user, name) {
            let key = main_key(&self.part_kind(&target)?);
            return Ok((target, key));
        }
        let known: Vec<&str> = props.0.iter().map(|(name, _)| &**name).collect();
        let hint = did_you_mean(name, known.iter().copied());
        let list = if known.is_empty() {
            format!("It names no parts, but has: {}", listed(&part))
        } else {
            format!("It has: {}", known.join(", "))
        };
        Err(EditError::not_found(format!(
            "\"{}\" has no part called `{name}`{} {list}",
            shown.layer.name(),
            ended(hint)
        )))
    }

    fn clear_named(
        &mut self,
        user: &Path,
        name: &str,
        target: &Path,
        key: Key,
    ) -> Result<(), EditError> {
        if let Some(id) = user.as_id() {
            if target == user {
                return self.set_named(id, name.into(), key, None);
            }
            self.change(id, |layer| {
                if let Some(Value::Set(set)) = layer.get(Key::Set).cloned() {
                    let mut set = (*set).clone();
                    set.0.remove(name);
                    layer.set(Key::Set, Value::Set(set.into()));
                }
            })?;
        }
        if target == user {
            Ok(())
        } else {
            self.set(target, key, None)
        }
    }

    /// Reads a value for a part, as loosely as if it were set directly.
    fn value_for(
        &mut self,
        target: &Path,
        name: &str,
        key: Key,
        json: &Json,
    ) -> Result<Value, EditError> {
        if key == Key::Of {
            let wanted = json
                .as_str()
                .ok_or_else(|| Expected::new("a component's name or ID", json).at(name))?;
            return self
                .component_named(wanted)
                .map(|(of, _)| Value::Ref(of.into()));
        }
        if key == Key::Go {
            return self.go_wanted(json).map_err(|error| error.on(name));
        }
        let now = Arc::clone(&self.part(target)?.layer);
        let kind = now.kind.clone();
        let map = JsonMap::from_iter([(key.name().to_owned(), json.clone())]);
        let mut notes = Vec::new();
        let loose = loose::read(
            &map,
            &kind,
            Setting {
                inside: LayoutMode::Free,
                now: Some(&now),
                letters: None,
            },
            &mut notes,
        )
        .map_err(|error| error.at(name))?;
        self.warnings.append(&mut notes);
        let tidied = loose
            .keys
            .into_iter()
            .find(|(found, _)| *found == key)
            .and_then(|(_, json)| json);
        Ok(key
            .read(tidied.as_ref().unwrap_or(json))
            .map_err(|error| error.at(name))?)
    }

    /// Changes several parts of a use at once.
    pub(super) fn set_parts(&mut self, user: &Path, json: &Json) -> Result<(), EditError> {
        let map = json.as_object().ok_or_else(|| {
            Expected::new("an object such as {\"Icon\":{\"fill\":\"#C8452F\"}}", json)
        })?;
        for (name, json) in map {
            let target = self.part_named(user, name)?;
            match json {
                Json::Object(map) => self.update(&target, map)?,
                // `null` puts a part back as the component has it.
                Json::Null => {
                    if let Some(inner) = target.inner() {
                        self.change(target.first(), |layer| {
                            if let Some(Value::Overrides(all)) = layer.get(Key::Override).cloned() {
                                let mut all = (*all).clone();
                                all.0.remove(&inner);
                                layer.set(Key::Override, Value::Overrides(all.into()));
                            }
                        })?;
                    }
                }
                _ => return Err(Expected::new("an object of keys", json).at(name).into()),
            }
        }
        Ok(())
    }

    /// Names parts of a component. A part can be given by its layer's name,
    /// and the key can be left out when it is clear.
    fn set_props(&mut self, id: Id, json: &Json) -> Result<(), EditError> {
        let map = json.as_object().ok_or_else(|| {
            Expected::new(
                "an object such as {\"label\":\"Title\"}, with a layer's name",
                json,
            )
        })?;
        let layer = self.layer(id)?;
        // The variants of a set each have layers of their own, so each keeps
        // its own list.
        let owners: Vec<Id> = if axes_of(layer).is_some() {
            self.doc.variants(id).map(|variant| variant.id).collect()
        } else {
            vec![id]
        };
        for owner in owners {
            let mut props = match self.layer(owner)?.get(Key::Props) {
                Some(Value::PropDefs(props)) => (**props).clone(),
                _ => PropDefs::default(),
            };
            for (name, json) in map {
                let def = if json.is_null() {
                    None
                } else {
                    Some(self.prop_def(owner, name, json)?)
                };
                match (props.0.iter().position(|(known, _)| **known == **name), def) {
                    (Some(at), Some(def)) => props.0[at].1 = def,
                    (Some(at), None) => {
                        props.0.remove(at);
                    }
                    (None, Some(def)) => props.0.push((name.as_str().into(), def)),
                    (None, None) => {}
                }
            }
            self.change(owner, |layer| {
                layer.set(Key::Props, Value::PropDefs(props.into()));
            })?;
        }
        Ok(())
    }

    fn prop_def(&self, component: Id, name: &str, json: &Json) -> Result<PropDef, EditError> {
        const WANTED: &str =
            "a layer in the component, such as \"Title\" or {\"layer\":\"Title\",\"key\":\"text\"}";
        let (layer, key) = match json {
            Json::Object(map) => (
                map.get("layer").and_then(Json::as_str),
                map.get("key").and_then(Json::as_str),
            ),
            // `Title.fill` names a key too, unless that is the layer's name.
            Json::String(words) => match words
                .rsplit_once('.')
                .filter(|(_, key)| loose_key(key).is_some())
            {
                Some((layer, key)) => (Some(layer), Some(key)),
                None => (Some(words.as_str()), None),
            },
            _ => (None, None),
        };
        let layer = layer.ok_or_else(|| Expected::new(WANTED, json).at(name))?;
        let (path, kind) = self
            .inside_component(component, layer)
            .map_err(|error| error.on(&format!("`{name}`")))?;
        let key = match key {
            Some(key) => loose_key(key)
                .ok_or_else(|| Expected::new("a key a layer can have", &json!(key)).at(name))?,
            None => main_key(&kind),
        };
        Ok(PropDef { layer: path, key })
    }

    /// A layer inside a component, by ID, path or name, and its kind. The
    /// path starts from the component's own layers.
    fn inside_component(&self, component: Id, wanted: &str) -> Result<(Path, Kind), EditError> {
        let layers = self.doc.subtree(component);
        // The parts of a component that is itself a use are that use's parts.
        if layers.first().is_some_and(|layer| layer.kind == Kind::Use)
            && let Ok(path) = self.part_named(&component.into(), wanted)
        {
            let kind = self.part_kind(&path)?;
            return Ok((path.inner().unwrap_or(path), kind));
        }
        if let Ok(path) = wanted.parse::<Path>()
            && let Some(layer) = layers.iter().find(|layer| layer.id == path.first())
            && (path.as_id().is_some() || self.part(&path).is_ok())
        {
            return Ok((path, layer.kind.clone()));
        }
        let named: Vec<_> = layers
            .iter()
            .filter(|layer| layer.name() == wanted)
            .collect();
        match named.as_slice() {
            [layer] => return Ok((layer.id.into(), layer.kind.clone())),
            [] => {}
            _ => {
                let list: Vec<String> = named.iter().map(|layer| layer.id.to_string()).collect();
                return Err(EditError::new(
                    Why::Unclear,
                    format!(
                        "{} layers in the component are called \"{wanted}\". Use an ID: {}",
                        named.len(),
                        list.join(", ")
                    ),
                ));
            }
        }
        // It may be a part of a component this one uses.
        if let Some((user, part)) = wanted.split_once('/')
            && let Some(user) = layers
                .iter()
                .find(|layer| layer.kind == Kind::Use && layer.name() == user.trim())
        {
            let path = self.part_named(&user.id.into(), part)?;
            let kind = self.part_kind(&path)?;
            return Ok((path, kind));
        }
        Err(EditError::not_found(format!(
            "the component has no layer `{wanted}`{}",
            did_you_mean(wanted, layers.iter().map(|layer| layer.name()))
        )))
    }

    /// The variant somebody asked for, checked against the ones there are.
    /// What they didn't mention stays as it is.
    fn variant_wanted(&self, user: &Path, json: &Json) -> Result<Theme, EditError> {
        let part = self.part(user)?;
        let shown = part.shows.first().copied().ok_or_else(|| {
            EditError::not_found(format!("{} has no component", self.called(user)))
        })?;
        let Some(set) = shown.doc.variant_set(shown.layer) else {
            return Err(EditError::not_found(format!(
                "\"{}\" has no variants",
                shown.layer.name()
            )));
        };
        let Some(axes) = axes_of(set) else {
            return Ok(Theme::default());
        };
        let choices = || {
            let list: Vec<String> = axes
                .0
                .iter()
                .map(|(axis, values)| format!("{axis}: {}", values.join(", ")))
                .collect();
            list.join(". ")
        };
        let mut variant = variant_of(shown.layer).cloned().unwrap_or_default();
        let mut choose = |axis: Option<&str>, value: &str| {
            let found = axes
                .0
                .iter()
                .filter(|(name, _)| axis.is_none_or(|axis| name.eq_ignore_ascii_case(axis)))
                .find_map(|(name, values)| {
                    values
                        .iter()
                        .find(|known| known.eq_ignore_ascii_case(value))
                        .map(|value| (name.clone(), value.clone()))
                });
            match found {
                Some((axis, value)) => {
                    variant.0.insert(axis, value);
                    Ok(())
                }
                None => Err(EditError::not_found(format!(
                    "\"{}\" has no variant `{value}`. It has {}",
                    set.name(),
                    choices()
                ))),
            }
        };
        match json {
            Json::Object(map) => {
                for (axis, value) in map {
                    let value = value
                        .as_str()
                        .ok_or_else(|| Expected::new("a word", value).at(axis))?;
                    choose(Some(axis), value)?;
                }
            }
            // `danger`, or `tone=danger, size=lg`.
            Json::String(words) => {
                for part in words
                    .split(',')
                    .map(str::trim)
                    .filter(|part| !part.is_empty())
                {
                    match part.split_once(['=', ':']) {
                        Some((axis, value)) => choose(Some(axis.trim()), value.trim())?,
                        None => choose(None, part)?,
                    }
                }
            }
            _ => return Err(Expected::new("an object such as {\"tone\":\"danger\"}", json).into()),
        }
        Ok(variant)
    }

    /// The theme somebody asked for. `"dark"` finds its own axis.
    fn theme_wanted(&self, json: &Json) -> Result<Theme, EditError> {
        let Some(word) = json.as_str() else {
            return match Key::Theme.read(json)? {
                Value::Theme(theme) => Ok((*theme).clone()),
                _ => Ok(Theme::default()),
            };
        };
        let axis = self
            .doc
            .axes()
            .iter()
            .find(|axis| axis.values.iter().any(|value| **value == *word));
        axis.map(|axis| Theme([(axis.name.clone(), word.into())].into()))
            .ok_or_else(|| {
                let known: Vec<String> = self
                    .doc
                    .axes()
                    .iter()
                    .map(|axis| format!("{}: {}", axis.name, axis.values.join(", ")))
                    .collect();
                let known = if known.is_empty() {
                    "This file has no themes yet. `setAxes` adds one".to_owned()
                } else {
                    format!("There is {}", known.join(". "))
                };
                EditError::not_found(format!("there is no theme `{word}`. {known}"))
            })
    }

    /// What is wrong with a theme, when it names something that isn't there.
    /// The axes of libraries count, because their components have those.
    #[must_use]
    pub fn theme_trouble(&self, theme: &Theme) -> Option<String> {
        let linked = self.doc.linked().values();
        let linked = linked.flat_map(|library| library.axes().iter());
        let axes: Vec<_> = self.doc.axes().iter().chain(linked).collect();
        theme.0.iter().find_map(|(name, value)| {
            let own = || axes.iter().filter(|axis| axis.name == *name);
            if own().any(|axis| axis.values.contains(value)) {
                return None;
            }
            Some(match own().next() {
                Some(axis) => format!(
                    "there is no theme `{name}: {value}`. `{name}` is {}",
                    axis.values.join(" or ")
                ),
                None if axes.is_empty() => format!(
                    "there is no theme `{name}: {value}`. This file has no themes yet. \
                     `setAxes` adds one"
                ),
                None => {
                    let names: Vec<&str> = axes.iter().map(|axis| &*axis.name).collect();
                    format!(
                        "there is no theme `{name}: {value}`. There are themes for {}",
                        names.join(", ")
                    )
                }
            })
        })
    }

    /// Every part of a use, for [`Self::rekey`].
    fn known_parts(&self, id: Id) -> Vec<Known> {
        let mut known = Vec::new();
        if let Some(whole) = expand(&self.doc, id) {
            whole.walk(&mut |part| {
                if let Some(path) = part.path.inner().filter(|_| part.path.first() == id) {
                    let kind = if part.of.is_some() {
                        Kind::Use
                    } else {
                        part.layer.kind.clone()
                    };
                    known.push(Known {
                        path,
                        name: part.layer.name().to_owned(),
                        kind,
                    });
                }
            });
        }
        known
    }

    /// Moves what a use changes to the same parts of the component it shows
    /// now. Parts are the same when their ID is, or their name and kind.
    ///
    /// What has nowhere to go stays when `keep` is set, so going back to an
    /// earlier variant brings it back. Otherwise it is dropped.
    fn rekey(&mut self, id: Id, old: &[Known], keep: bool) -> Result<(), EditError> {
        // Stand-ins hide the parts they replace, so look without them.
        let new = {
            let mut bare = self.doc.clone();
            let own = bare.children(&id.into()).to_vec();
            for child in own {
                bare.cut(child);
            }
            let slots: Vec<Path> = bare.filled(id).map(|(path, _)| path.clone()).collect();
            for child in slots
                .iter()
                .flat_map(|slot| bare.children(slot).to_vec())
                .collect::<Vec<_>>()
            {
                bare.cut(child);
            }
            let bare = Self {
                doc: bare,
                before: self.before.clone(),
                ids: self.ids.clone(),
                warnings: Vec::new(),
                named: None,
            };
            bare.known_parts(id)
        };
        let to = |path: &Path| -> Option<Path> {
            if new.iter().any(|known| known.path == *path) {
                return Some(path.clone());
            }
            let was = old.iter().find(|known| known.path == *path)?;
            let alike = |known: &&Known| known.name == was.name && known.kind == was.kind;
            let place = old
                .iter()
                .filter(alike)
                .position(|known| known.path == *path)?;
            new.iter()
                .filter(alike)
                .nth(place)
                .map(|known| known.path.clone())
        };
        let start = Path::from(id);
        let layer = self.layer(id)?.clone();
        if let Some(Value::Overrides(all)) = layer.get(Key::Override) {
            let mut moved = Overrides::default();
            for (path, props) in &all.0 {
                if let Some(path) = to(path).or_else(|| keep.then(|| path.clone())) {
                    moved.0.entry(path).or_default().extend(props);
                }
            }
            self.change(id, |layer| {
                layer.set(Key::Override, Value::Overrides(moved.into()));
            })?;
        }
        if let (false, Some(Value::Set(set))) = (keep, layer.get(Key::Set)) {
            let known: BTreeSet<Name> = self.part(&start)?.shows.first().map_or_default(|shown| {
                props_of(*shown)
                    .0
                    .into_iter()
                    .map(|(name, _)| name)
                    .collect()
            });
            let mut set = (**set).clone();
            set.0.retain(|name, _| known.contains(name));
            self.change(id, |layer| layer.set(Key::Set, Value::Set(set.into())))?;
        }
        let mut lost = 0;
        let slots: Vec<(Path, Vec<Id>)> = self
            .doc
            .filled(id)
            .map(|(path, ids)| (path.clone(), ids.to_vec()))
            .collect();
        for (slot, ids) in slots {
            let Some(inner) = slot.inner() else {
                continue;
            };
            match to(&inner) {
                Some(moved) if moved != inner => {
                    let into = start.join_all(&moved);
                    for child in ids {
                        self.doc.unlist(child);
                        self.doc.attach(child, &into, usize::MAX);
                    }
                }
                None if !keep => {
                    lost += ids.len();
                    for child in ids {
                        self.remove(&child.into(), Users::Detach)?;
                    }
                }
                _ => {}
            }
        }
        for child in self.doc.children(&start).to_vec() {
            let Some(inner) = self
                .doc
                .layer(child)
                .and_then(|layer| replaces(layer))
                .and_then(Path::inner)
            else {
                continue;
            };
            match to(&inner) {
                Some(moved) if moved != inner => self.change(child, |layer| {
                    layer.set(Key::Replaces, Value::Path(start.join_all(&moved)));
                })?,
                None if !keep => {
                    lost += 1;
                    self.remove(&child.into(), Users::Detach)?;
                }
                _ => {}
            }
        }
        if lost > 0 {
            let called = self.called(&start);
            self.warn(format!("{called}: {lost} of the layers put into it have no place in the new component, so they were removed"));
        }
        Ok(())
    }

    /// Makes a layer that takes a part's place in one use.
    pub(super) fn stand_in(&mut self, path: &Path, spec: &Spec) -> Result<Id, EditError> {
        let old = Arc::clone(&self.part(path)?.layer);
        let into = Path::from(path.first());
        let mut spec = spec.clone();
        for key in [Key::X, Key::Y, Key::Place, Key::Pin, Key::Span] {
            if let (None, Some(value)) = (spec.props.get(key), old.get(key)) {
                spec.props.set(key, value.clone());
            }
        }
        self.fits(&into, spec.depth())?;
        spec.props.set(Key::Replaces, Value::Path(path.clone()));
        let mut later = Vec::new();
        let id = self.make(&into, &spec, &mut later);
        self.doc.attach(id, &into, usize::MAX);
        // What the use changed about the old part no longer shows.
        if let Some(inner) = path.inner() {
            self.change(path.first(), |layer| {
                if let Some(Value::Overrides(all)) = layer.get(Key::Override).cloned() {
                    let mut all = (*all).clone();
                    all.0.retain(|path, _| !path.starts_with(&inner));
                    layer.set(Key::Override, Value::Overrides(all.into()));
                }
            })?;
        }
        self.finish_later(&later)?;
        self.check_loops(id)?;
        Ok(id)
    }

    /// A new use of a component, as big as the component is.
    pub(super) fn use_of(component: Component<'_>) -> Layer {
        let layer = component.layer;
        let set = component.doc.variant_set(layer);
        let mut made = Layer::new(layer.id, layer.parent.clone(), Kind::Use);
        made.set(
            Key::Of,
            Value::Ref(zoba_file::Ref::from(set.map_or(layer.id, |set| set.id)).into()),
        );
        if let (Some(_), Some(variant)) = (set, variant_of(layer)) {
            made.set(Key::Variant, Value::Theme(variant.clone().into()));
        }
        for key in [Key::X, Key::Y, Key::Place, Key::Pin, Key::Span] {
            if let Some(value) = layer.get(key) {
                made.set(key, value.clone());
            }
        }
        made
    }

    /// Whether a layer is a component, a set, or a variant in one.
    pub(super) fn is_reusable(&self, id: Id) -> bool {
        self.doc
            .layer(id)
            .is_some_and(|layer| is_component_or_set(layer))
    }
}

/// The parts inside another that go by a name, or by several with slashes
/// between them, from the outside in.
fn named_in<'p, 'a>(whole: &'p Part<'a>, wanted: &str) -> Vec<&'p Part<'a>> {
    let mut found: Vec<&Part<'_>> = Vec::new();
    whole.walk(&mut |part| {
        if part.layer.name() == wanted && part.path != whole.path {
            found.push(part);
        }
    });
    if found.is_empty()
        && let Some((holder, rest)) = wanted.split_once('/')
    {
        for part in named_in(whole, holder.trim())
            .into_iter()
            .flat_map(|holder| named_in(holder, rest.trim()))
        {
            if !found.iter().any(|known| known.path == part.path) {
                found.push(part);
            }
        }
    }
    found
}

/// A hint that more words come after.
fn ended(hint: String) -> String {
    if hint.is_empty() { ".".into() } else { hint }
}

/// A key by its own name, or one people know it by.
fn loose_key(name: &str) -> Option<Key> {
    name.parse()
        .ok()
        .or_else(|| zoba_file::alias(name)?.parse().ok())
}

/// The parts of a use, for somebody who asked for one that isn't there.
fn listed(whole: &Part<'_>) -> String {
    let mut all = Vec::new();
    whole.walk(&mut |part| {
        let steps = &part.path.steps()[1.min(part.path.steps().len() - 1)..];
        if part.path != whole.path
            && let Some(path) = crate::expand::join(steps.iter().copied())
        {
            let kind = if part.of.is_some() {
                "use"
            } else {
                part.layer.kind.name()
            };
            all.push(format!("{path} {kind} \"{}\"", part.layer.name()));
        }
    });
    let more = all.len().saturating_sub(30);
    all.truncate(30);
    if all.is_empty() {
        return "none".into();
    }
    if more > 0 {
        format!("{}, and {more} more", all.join(", "))
    } else {
        all.join(", ")
    }
}
