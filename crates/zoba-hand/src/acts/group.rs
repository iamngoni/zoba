//
//  Zoba
//  group.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Layers put together: in groups, frames and layouts, as one shape, behind a
//! mask, and as components.

use std::sync::Arc;

use serde_json::{Value as Json, json};
use zoba_doc::{At, Document, Draft, EditError, Shape, Sizing};
use zoba_file::{Id, JsonMap, Key, Kind, LayoutMode, Path};
use zoba_view::{Axis, View, Views};

use crate::{
    drag::{Part, neat, settled},
    hand::Hand,
    landing::{Cargo, Landing},
};

/// The colour that components and what shows them are marked with.
const REUSE: &str = "#8E44EC";

/// How much room is around one layer that gets a layout.
const ROOM: f64 = 10.0;

fn map(layer: Json) -> JsonMap {
    match layer {
        Json::Object(map) => map,
        _ => JsonMap::new(),
    }
}

/// Everything a layer is in, from the outermost to itself.
fn line_of(view: &View, path: &Path) -> Vec<Path> {
    let laid = view.holder(path);
    let line = laid.as_ref().map_or_default(|laid| laid.line(path));
    line.iter().map(|placed| placed.node.path.clone()).collect()
}

/// Brings layers from different places into the innermost thing that all of
/// them are in, so that they can be put together. They stay where they are on
/// the page.
fn gather(draft: &mut Draft, view: &View, page: Id, parts: &[Part]) -> Result<(), EditError> {
    let Some(first) = parts.first() else {
        return Ok(());
    };
    if parts.iter().all(|part| part.parent == first.parent) {
        return Ok(());
    }
    let mut lines: Vec<Vec<Path>> = parts.iter().map(|part| line_of(view, &part.path)).collect();
    // None of them can hold itself.
    for line in &mut lines {
        line.pop();
    }
    let shared = (0..lines[0].len())
        .take_while(|at| {
            let own = lines[0].get(*at);
            own.is_some() && lines.iter().all(|line| line.get(*at) == own)
        })
        .count();
    let mut landing = match shared.checked_sub(1).map(|at| &lines[0][at]) {
        Some(into) => Landing::into(view, into, (0.0, 0.0), &Cargo::default())
            .unwrap_or_else(|| Landing::on_page(page)),
        None => Landing::on_page(page),
    };
    // They end up where the topmost of them is seen, and each of the others
    // is still under the one that was over it.
    if let (Some(part), Some(line)) = (parts.last(), lines.last()) {
        let own = line.get(shared).unwrap_or(&part.path);
        landing.at = At::After(own.last());
    }
    for part in parts.iter().rev() {
        if part.parent != landing.into {
            draft.move_to(&part.path, &landing.into, landing.at)?;
            draft.update(&part.path, &settled(part, &landing, (0.0, 0.0)))?;
        }
        landing.at = At::Before(part.path.last());
    }
    Ok(())
}

/// Makes a frame as big as it is now, so that it stays that way when what is
/// in it moves.
fn fix_size(draft: &mut Draft, views: &Views, path: &Path) -> Result<(), EditError> {
    let view = views.of(draft.doc());
    let laid = view.holder(path);
    let Some(rect) = laid.and_then(|laid| Some(laid.find(path)?.node.rect)) else {
        return Ok(());
    };
    let layer = path.as_id().and_then(|id| draft.doc().layer(id)).cloned();
    let mut keys = JsonMap::new();
    for (key, name, now) in [(Key::W, "w", rect.w), (Key::H, "h", rect.h)] {
        if layer.as_ref().is_none_or(|layer| layer.get(key).is_none()) {
            keys.insert(name.into(), neat(now));
        }
    }
    draft.update(path, &keys)
}

/// A name nothing in the design has yet.
fn new_name(doc: &Document, name: &str) -> String {
    let is_taken = |name: &str| doc.layers().any(|layer| layer.name() == name);
    if !is_taken(name) {
        return name.to_owned();
    }
    let mut names = (2..).map(|count| format!("{name} {count}"));
    names.find(|name| !is_taken(name)).unwrap_or_default()
}

/// What sets variants apart, read from their names: the name they share, and
/// for each axis the value of each of them.
///
/// `Button/Large/Hover` and `size=Large, state=Hover` both say it.
fn axes_of(names: &[String]) -> (String, Vec<(String, Vec<String>)>) {
    let pairs: Vec<Vec<(&str, &str)>> = names
        .iter()
        .map(|name| {
            let parts = name.split(',').filter_map(|part| part.split_once('='));
            parts
                .map(|(axis, value)| (axis.trim(), value.trim()))
                .collect()
        })
        .collect();
    let first = &pairs[0];
    let is_paired = !first.is_empty()
        && pairs.iter().all(|own| {
            let axes = own.iter().map(|(axis, _)| axis);
            axes.eq(first.iter().map(|(axis, _)| axis))
        });
    if is_paired {
        let axes = first.iter().enumerate().map(|(at, (axis, _))| {
            let values = pairs.iter().map(|own| own[at].1.to_owned());
            ((*axis).to_owned(), values.collect())
        });
        return ("Component".to_owned(), axes.collect());
    }
    let parts: Vec<Vec<&str>> = names
        .iter()
        .map(|name| name.split('/').map(str::trim).collect())
        .collect();
    let least = parts.iter().map(Vec::len).min().unwrap_or(1);
    let is_shared = |at: usize| parts.iter().all(|own| own[at] == parts[0][at]);
    let shared = (0..least.saturating_sub(1))
        .take_while(|at| is_shared(*at))
        .count();
    let name = if shared > 0 {
        parts[0][..shared].join("/")
    } else {
        "Component".to_owned()
    };
    let depth = parts[0].len();
    let is_even = shared > 0 && parts.iter().all(|own| own.len() == depth);
    let axes = if is_even && depth > shared {
        const USUAL: [&str; 3] = ["variant", "state", "size"];
        let axes = (shared..depth).enumerate().map(|(count, at)| {
            let axis = USUAL.get(count).map_or_else(
                || format!("property {}", count + 1),
                |name| (*name).to_owned(),
            );
            (axis, parts.iter().map(|own| own[at].to_owned()).collect())
        });
        axes.collect()
    } else {
        vec![("variant".to_owned(), names.to_vec())]
    };
    (name, axes)
}

/// Values that are all different, so that each says which one is meant.
fn distinct(values: &[Vec<String>]) -> bool {
    values
        .iter()
        .enumerate()
        .all(|(at, own)| !values[..at].contains(own))
}

impl Hand {
    /// Puts what is selected in something new, which is then selected.
    pub(super) fn wrap(
        &mut self,
        what: String,
        layer: &JsonMap,
        then: impl FnOnce(&mut Draft, &Views, &Path) -> Result<(), EditError>,
    ) -> bool {
        let parts = self.parts();
        if parts.is_empty() {
            return false;
        }
        let view = Arc::clone(self.view());
        let page = self.page;
        let paths: Vec<Path> = parts.iter().map(|part| part.path.clone()).collect();
        let mut made = None;
        let is_done = self.change(what, |draft, views| {
            gather(draft, &view, page, &parts)?;
            let new = Path::from(views.wrap(draft, &paths, layer)?);
            then(draft, views, &new)?;
            made = Some(new);
            Ok(())
        });
        if is_done {
            self.picked = made.into_iter().collect();
        }
        is_done
    }

    pub(super) fn group(&mut self) {
        let what = format!("Grouped {}", self.called(&self.outer()));
        self.wrap(what, &map(json!({"type": "group"})), |_, _, _| Ok(()));
    }

    /// Puts what is selected in a frame that is as big as it.
    pub(super) fn enclose(&mut self) {
        let what = format!("Put {} in a frame", self.called(&self.outer()));
        self.wrap(what, &map(json!({"type": "frame"})), fix_size);
    }

    /// Takes groups and frames away, and selects what was in them.
    pub(super) fn ungroup(&mut self) {
        let picked = self.outer();
        let holds = |path: &&Path| {
            matches!(
                self.kind_of(path),
                Some(Kind::Group | Kind::Frame | Kind::Use)
            )
        };
        let own: Vec<Path> = picked.iter().filter(holds).cloned().collect();
        if own.is_empty() {
            return;
        }
        let what = format!("Ungrouped {}", self.called(&own));
        let mut inner: Vec<Path> = picked
            .iter()
            .filter(|path| !own.contains(path))
            .cloned()
            .collect();
        let mut freed = Vec::new();
        let is_done = self.change(what, |draft, views| {
            for path in &own {
                freed.extend(views.unwrap(draft, path)?.into_iter().map(Path::from));
            }
            Ok(())
        });
        if is_done {
            inner.extend(freed);
            self.picked = inner;
        }
    }

    /// Gives a frame a layout, or puts layers in a new frame that has one.
    /// Without an axis, where the layers are now says which way it goes.
    pub fn lay_out(&mut self, axis: Option<Axis>) {
        let parts = self.parts();
        if let [only] = &parts[..] {
            let (node, path) = (only.node(), only.path.clone());
            let is_frame = matches!(node.shape, Shape::Frame) && node.of.is_none();
            let is_group = matches!(node.shape, Shape::Group { combine: None });
            if is_frame || is_group && !node.children.is_empty() {
                let what = format!("Gave {} a layout", self.called(std::slice::from_ref(&path)));
                self.change(what, |draft, views| {
                    if is_group {
                        views.enframe(draft, &path)?;
                    }
                    views.lay_out(draft, &path, axis)
                });
                return;
            }
        }
        let is_one = parts.len() == 1;
        let what = format!("Put {} in a layout", self.called(&self.outer()));
        self.wrap(
            what,
            &map(json!({"type": "frame"})),
            |draft, views, path| {
                views.lay_out(draft, path, axis)?;
                if is_one {
                    // One by itself gets some room around it.
                    let view = views.of(draft.doc());
                    let laid = view.holder(path);
                    let mut keys = map(json!({"padding": ROOM}));
                    if let Some(own) = laid.as_ref().and_then(|laid| laid.find(path)) {
                        let flows = own
                            .parent
                            .is_some_and(|parent| parent.layout.mode != LayoutMode::Free);
                        if !flows {
                            keys.extend(zoba_view::shifted(own.node, (-ROOM, -ROOM)));
                        }
                    }
                    draft.update(path, &keys)?;
                }
                Ok(())
            },
        );
    }

    /// Takes the layout of every selected frame away.
    pub(super) fn lay_free(&mut self) {
        let picked = self.picked.clone();
        let doc = self.view().doc();
        let has_layout = |path: &&Path| {
            let layer = path.as_id().and_then(|id| doc.layer(id));
            layer.is_some_and(|layer| layer.layout() != LayoutMode::Free)
        };
        let own: Vec<Path> = picked.iter().filter(has_layout).cloned().collect();
        if own.is_empty() {
            return;
        }
        let what = format!("Took the layout of {} away", self.called(&own));
        self.change(what, |draft, views| {
            own.iter().try_for_each(|path| views.lay_free(draft, path))
        });
    }

    /// Makes one shape of several, or joins the shapes of a group another
    /// way. They all stay in there, and can still be changed.
    pub(super) fn combine(&mut self, how: &str, did: &str) {
        let parts = self.parts();
        let keys = |hand: &Self, part: &Part| -> JsonMap {
            let layer = hand.layer_keys(&part.path);
            let mut keys = JsonMap::new();
            for name in ["fill", "stroke", "effects"] {
                if let Some(value) = layer.get(name) {
                    keys.insert(name.into(), value.clone());
                }
            }
            // Words and icons are black when they don't say otherwise.
            if matches!(part.node().shape, Shape::Text(_) | Shape::Icon(_)) {
                keys.entry("fill").or_insert_with(|| json!("#000000"));
            }
            keys
        };
        if let [only] = &parts[..] {
            let node = only.node();
            let Shape::Group { combine } = &node.shape else {
                self.cannot("Select two or more shapes to make one of them");
                return;
            };
            let mut own = map(json!({"combine": how}));
            if combine.is_none() && node.fills.is_empty() && node.borders.is_empty() {
                let children = node.children.iter();
                let children =
                    children.filter_map(|child| Part::new(self.view(), self.page, &child.path));
                let children: Vec<Part> = children.collect();
                let first = if how == "subtract" {
                    children.first()
                } else {
                    children.last()
                };
                own.extend(first.map_or_else(JsonMap::new, |part| keys(self, part)));
            }
            let path = only.path.clone();
            let what = format!("{did} {}", self.called(std::slice::from_ref(&path)));
            self.change(what, |draft, _| draft.update(&path, &own));
            return;
        }
        // It looks like the topmost one, or like what others are cut out of.
        let first = if how == "subtract" {
            parts.first()
        } else {
            parts.last()
        };
        let Some(first) = first else { return };
        let mut layer = keys(self, first);
        layer.insert("type".into(), json!("group"));
        layer.insert("combine".into(), json!(how));
        let what = format!("{did} {}", self.called(&self.outer()));
        self.wrap(what, &layer, |_, _, _| Ok(()));
    }

    /// Shows layers only where the lowest of them is. One by itself masks
    /// what is over it, or stops doing so.
    pub(super) fn mask(&mut self) {
        let picked = self.outer();
        if picked.len() == 1 {
            self.switch(Key::Mask, "Masked with", "Stopped masking with");
            return;
        }
        let what = format!("Masked {}", self.called(&picked));
        let layer = map(json!({"type": "group", "name": "Masked"}));
        self.wrap(what, &layer, |draft, _, path| {
            let lowest = draft.doc().children(path).first().copied();
            let keys = map(json!({"mask": true}));
            lowest.map_or(Ok(()), |id| draft.update(&id.into(), &keys))
        });
    }

    /// Makes what is selected something that can be used again and again.
    pub(super) fn make_component(&mut self) {
        let picked = self.outer();
        let keys = |doc: &Document, path: &Path| {
            let mut keys = map(json!({"component": true}));
            let layer = path.as_id().and_then(|id| doc.layer(id));
            if layer.is_some_and(|layer| layer.get(Key::Name).is_none()) {
                let title = layer.and_then(|layer| doc.title(layer));
                let name = title.map_or_else(|| "Component".to_owned(), |title| title.to_string());
                keys.insert("name".into(), new_name(doc, &name).into());
            }
            keys
        };
        if let [only] = &picked[..] {
            let doc = self.view().doc();
            let layer = only.as_id().and_then(|id| doc.layer(id));
            if layer.is_some_and(|layer| layer.is_component()) {
                self.cannot(format!("{} is a component already", self.called(&picked)));
                return;
            }
            let what = format!("Made {} a component", self.called(&picked));
            self.change(what, |draft, _| {
                let keys = keys(draft.doc(), only);
                draft.update(only, &keys)
            });
            return;
        }
        let what = format!("Made a component of {}", self.called(&picked));
        self.wrap(
            what,
            &map(json!({"type": "frame"})),
            |draft, views, path| {
                fix_size(draft, views, path)?;
                let keys = keys(draft.doc(), path);
                draft.update(path, &keys)
            },
        );
    }

    /// Makes several components versions of one.
    pub(super) fn make_variants(&mut self) {
        let parts = self.parts();
        let doc = self.view().doc();
        let layers = parts
            .iter()
            .filter_map(|part| doc.layer(part.path.as_id()?));
        let own: Vec<_> = layers
            .filter(|layer| layer.is_component() && layer.get(Key::Variant).is_none())
            .cloned()
            .collect();
        if own.len() < 2 || own.len() < parts.len() {
            self.cannot("Select two or more components to make them variants of one");
            return;
        }
        let names: Vec<String> = own
            .iter()
            .map(|layer| {
                let title = doc.title(layer);
                title.map_or_else(|| "Variant".to_owned(), |title| title.to_string())
            })
            .collect();
        let (name, mut axes) = axes_of(&names);
        let values = |axes: &[(String, Vec<String>)]| -> Vec<Vec<String>> {
            let each = (0..own.len()).map(|at| {
                let values = axes.iter().map(|(_, values)| values[at].clone());
                values.collect()
            });
            each.collect()
        };
        if !distinct(&values(&axes)) {
            // Names that say the same can't tell them apart.
            let numbers = (1..=own.len()).map(|count| count.to_string());
            axes = vec![("variant".to_owned(), numbers.collect())];
        }
        let lists: JsonMap = axes
            .iter()
            .map(|(axis, values)| {
                let mut list: Vec<&String> = Vec::new();
                for value in values {
                    if !list.contains(&value) {
                        list.push(value);
                    }
                }
                (axis.clone(), json!(list))
            })
            .collect();
        let what = format!(
            "Made {} variants of one component",
            self.called(&self.outer())
        );
        let ids: Vec<Id> = own.iter().map(|layer| layer.id).collect();
        self.wrap(what, &set_layer(), |draft, views, path| {
            finish_set(draft, views, path)?;
            let name = new_name(draft.doc(), &name);
            let keys = map(json!({"name": name, "variants": lists}));
            draft.update(path, &keys)?;
            for (at, id) in ids.iter().enumerate() {
                let own: JsonMap = axes
                    .iter()
                    .map(|(axis, values)| (axis.clone(), json!(values[at])))
                    .collect();
                let keys = map(json!({"variant": own}));
                draft.update(&(*id).into(), &keys)?;
            }
            Ok(())
        });
    }

    /// Adds a copy of a component beside it, as another version of it.
    pub(super) fn add_variant(&mut self) {
        let picked = self.outer();
        let doc = self.view().doc();
        let Some(id) = picked.first().and_then(Path::as_id) else {
            return;
        };
        let Some(layer) = doc.layer(id).cloned() else {
            return;
        };
        let set = if layer.get(Key::Variants).is_some() {
            Some(id)
        } else {
            doc.variant_set(&layer).map(|set| set.id)
        };
        let what = format!("Added a variant of {}", self.called(&picked));
        let mut made = None;
        if let Some(set) = set {
            // The one that is selected, or else the last one, is where it
            // starts from.
            let last = doc.variants(set).last().map(|layer| layer.id);
            let from = if set == id { last } else { Some(id) };
            let Some(from) = from else { return };
            self.change(what, |draft, views| {
                let new = one_more(draft, set, from)?;
                made = Some(new);
                make_room(draft, views, set, new)
            });
        } else if layer.is_component() {
            let name = doc
                .title(&layer)
                .map_or_else(|| new_name(doc, "Component"), std::borrow::Cow::into_owned);
            self.picked = vec![id.into()];
            self.wrap(what, &set_layer(), |draft, views, path| {
                finish_set(draft, views, path)?;
                let keys = map(json!({"name": name, "variants": {"variant": ["default"]}}));
                draft.update(path, &keys)?;
                let keys = map(json!({"variant": {"variant": "default"}}));
                draft.update(&id.into(), &keys)?;
                made = Some(one_more(draft, path.last(), id)?);
                Ok(())
            });
        }
        if let Some(made) = made.filter(|made| self.view().doc().layer(*made).is_some()) {
            self.picked = vec![made.into()];
        }
    }

    /// Turns uses of components into plain layers.
    pub(super) fn detach(&mut self) {
        let own: Vec<Path> = self
            .parts()
            .into_iter()
            .filter(|part| part.node().of.is_some())
            .map(|part| part.path)
            .collect();
        if own.is_empty() {
            return;
        }
        let what = format!("Detached {}", self.called(&own));
        self.change(what, |draft, _| {
            own.iter().try_for_each(|path| draft.detach(path))
        });
    }

    /// Takes back what uses change about their components.
    pub(super) fn reset(&mut self) {
        let is_changed = |path: &&Path| {
            let is_use = path
                .as_id()
                .and_then(|id| self.view().doc().layer(id))
                .is_some_and(|layer| layer.kind == Kind::Use);
            is_use || path.as_id().is_none()
        };
        let picked = self.outer();
        let own: Vec<Path> = picked.iter().filter(is_changed).cloned().collect();
        if own.is_empty() {
            return;
        }
        let what = format!("Reset {}", self.called(&own));
        self.change(what, |draft, _| {
            own.iter().try_for_each(|path| draft.reset(path))
        });
    }

    /// Shows another component where uses of one are selected. `of` is its
    /// ID or its name, with that of its library in front.
    pub fn swap(&mut self, of: &str) {
        let own: Vec<Path> = self
            .parts()
            .into_iter()
            .filter(|part| part.node().of.is_some())
            .map(|part| part.path)
            .collect();
        if own.is_empty() {
            return;
        }
        let what = format!("Swapped {}", self.called(&own));
        let keys = map(json!({"of": of}));
        self.change(what, |draft, _| {
            own.iter().try_for_each(|path| draft.update(path, &keys))
        });
    }
}

/// The frame around variants: easy to tell from a screen.
fn set_layer() -> JsonMap {
    map(json!({
        "type": "frame",
        "stroke": {"paint": REUSE, "width": 1, "align": "inside", "dash": [6, 4]},
        "radius": 8,
    }))
}

/// Gives the frame around variants a layout, with some room around them.
fn finish_set(draft: &mut Draft, views: &Views, path: &Path) -> Result<(), EditError> {
    const AROUND: f64 = 20.0;
    let children = draft.doc().children(path).len();
    views.lay_out(draft, path, None)?;
    let view = views.of(draft.doc());
    let laid = view.holder(path);
    let mut keys = map(json!({"padding": AROUND}));
    if let Some(own) = laid.as_ref().and_then(|laid| laid.find(path)) {
        let is_tight = own.node.layout.row_gap.max(own.node.layout.column_gap) < AROUND;
        if children < 2 || is_tight {
            keys.insert("gap".into(), json!(AROUND));
        }
        if own
            .parent
            .is_none_or(|parent| parent.layout.mode == LayoutMode::Free)
        {
            keys.extend(zoba_view::shifted(own.node, (-AROUND, -AROUND)));
        }
    }
    draft.update(path, &keys)
}

/// Copies a variant, with a value nobody has yet on the first axis.
fn one_more(draft: &mut Draft, set: Id, from: Id) -> Result<Id, EditError> {
    let layer = draft.doc().layer(set).map(|layer| layer.to_json());
    let mut lists = layer
        .and_then(|layer| layer.get("variants")?.as_object().cloned())
        .unwrap_or_default();
    let mut own = draft
        .doc()
        .layer(from)
        .and_then(|layer| layer.to_json().get("variant")?.as_object().cloned())
        .unwrap_or_default();
    if let Some((axis, values)) = lists.iter_mut().next()
        && let Some(values) = values.as_array_mut()
    {
        let mut names = (values.len() + 1..).map(|count| json!(format!("variant {count}")));
        let name = names
            .find(|name| !values.contains(name))
            .unwrap_or_default();
        values.push(name.clone());
        own.insert(axis.clone(), name);
    }
    draft.update(&set.into(), &map(json!({"variants": lists})))?;
    let changes = map(json!({"component": true, "variant": own, "name": null}));
    draft.copy(&from.into(), &set.into(), At::After(from), &changes)
}

/// Puts a new variant under the others, in a set that has no layout.
fn make_room(draft: &mut Draft, views: &Views, set: Id, new: Id) -> Result<(), EditError> {
    const BETWEEN: f64 = 20.0;
    let (set, new) = (Path::from(set), Path::from(new));
    let view = views.of(draft.doc());
    let laid = view.holder(&set);
    let Some(node) = laid.as_ref().and_then(|laid| Some(laid.find(&set)?.node)) else {
        return Ok(());
    };
    let own = node.children.iter().find(|child| child.path == new);
    let Some(own) = own.filter(|_| node.layout.mode == LayoutMode::Free) else {
        return Ok(());
    };
    let others = node.children.iter().filter(|child| child.path != new);
    let lowest = others
        .map(|child| child.bounds().bottom())
        .fold(0.0, f64::max);
    let bounds = own.bounds();
    let by = lowest + BETWEEN - bounds.y;
    draft.update(&new, &zoba_view::shifted(own, (0.0, by)))?;
    if node.h == Sizing::Hug {
        return Ok(());
    }
    let after = (node.rect.h - lowest).max(0.0);
    let keys = map(json!({"h": neat(lowest + BETWEEN + bounds.h + after)}));
    draft.update(&set, &keys)
}

#[cfg(test)]
#[path = "group_tests.rs"]
mod tests;
