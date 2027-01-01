//
//  Zoba
//  reuse.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Components: which variant is shown, and what each use says for itself.

use std::{rc::Rc, sync::Arc};

use serde_json::{Value as Json, json};
use zoba_doc::{Component, Document, EditError, Why, expand};
use zoba_file::{Id, JsonMap, Key, Kind, Layer, Name, Path, PropDef, SetValues, Theme, Value};
use zoba_hand::name_of;

use super::{
    Cell, Change, Did, Field, Room, Section, Shows,
    cells::{Number, Topic, options},
    chosen::{Chosen, One},
    coats, given, kinds, place,
    several::Shape,
};
use crate::rows::chain;

/// The component that a use shows, and the design that is in.
fn shown<'a>(doc: &'a Document, one: &One) -> Option<Component<'a>> {
    let whole = expand(doc, one.path.first())?;
    whole.find(&one.path)?.shows.first().copied()
}

/// The set of variants that a layer can have another one shown of: that of the
/// use it is or is in, or that of the component it is drawn in.
pub(super) fn set_around(doc: &Document, path: &Path) -> Option<Arc<Layer>> {
    let first = doc.layer(path.first())?;
    if first.kind == Kind::Use {
        let whole = expand(doc, first.id)?;
        let line = chain(&whole, path);
        let user = line.into_iter().rev().find(|own| !own.shows.is_empty())?;
        let shown = user.shows.first()?;
        return shown.doc.variant_set(shown.layer).cloned();
    }
    let mut line = std::iter::once(first).chain(doc.above(first.id));
    line.find_map(|own| doc.variant_set(own)).cloned()
}

fn variant(layer: &Layer) -> Theme {
    match layer.get(Key::Variant) {
        Some(Value::Theme(own)) => (**own).clone(),
        _ => Theme::default(),
    }
}

/// The name of the component that all of them show.
pub(super) fn component(chosen: &Chosen) -> Option<Arc<str>> {
    let doc = chosen.doc();
    let name = |one: &One| {
        let shown = shown(doc, one)?;
        let set = shown.doc.variant_set(shown.layer);
        Some(name_of(shown.doc, set.unwrap_or(shown.layer)))
    };
    Some(chosen.agree(name)??.into())
}

/// Which variant is shown: a pick for each way they differ.
fn variants(chosen: &Chosen) -> Vec<Cell> {
    let doc = chosen.doc();
    let first = shown(doc, chosen.first());
    let set = first.and_then(|own| own.doc.variant_set(own.layer));
    let Some(Value::VariantAxes(axes)) = set.and_then(|set| set.get(Key::Variants)) else {
        return Vec::new();
    };
    let own = axes.0.iter().map(|(axis, values)| {
        let value = |one: &One| {
            let own = shown(doc, one)?;
            variant(own.layer).0.get(axis).cloned()
        };
        let now = chosen.agree(value).flatten();
        let shows = Shows::Pick {
            now: now.and_then(|now| values.iter().position(|own| *own == now)),
            options: values
                .iter()
                .map(|own| super::capital(own).into())
                .collect(),
        };
        let topic = chosen.topic(Key::Variant, super::capital(axis), "variant");
        let (name, values) = (Arc::clone(axis), values.clone());
        let mut cell = topic.cell(shows, None, move |topic, did| {
            let Did::Chose(at) = did else { return None };
            topic.put_all(&json!({ &*name: **values.get(*at)? }))
        });
        cell.id = format!("variant.{axis}").into();
        cell.room = Room::Whole;
        cell
    });
    own.collect()
}

/// A cell for any key of a layer, wherever it stands.
fn by_key(chosen: &Chosen, key: Key, label: &str) -> Vec<Cell> {
    let topic = chosen.topic(key, label, label.to_lowercase());
    let one = |cell: Cell| vec![cell];
    match key {
        Key::Hidden => one(shown_or_not(topic)),
        Key::Text | Key::Font | Key::Name | Key::Url | Key::Link | Key::About | Key::Data => {
            one(topic.words(""))
        }
        Key::Icon => one(kinds::icon_name(topic)),
        Key::Of => one(given::component(topic)),
        Key::Fill => coats::named(chosen, label),
        Key::X | Key::Y | Key::W | Key::H => one(place::side(chosen, key)),
        Key::Opacity => one(topic.number(Number::SHARE)),
        Key::Hole => one(topic.number(Number::SHARE.usually(0.0))),
        Key::FontSize => one(topic.number(Number::LENGTH.usually(16.0))),
        Key::Weight => one(topic.number(Number {
            usual: 400.0,
            least: 1.0,
            most: 1000.0,
            step: 100.0,
            ..Number::default()
        })),
        Key::LineHeight => one(topic.number(Number::LENGTH.usually(1.2))),
        Key::Rotate | Key::Tracking | Key::Raise => one(topic.number(Number::default())),
        Key::MinW | Key::MaxW | Key::MinH | Key::MaxH | Key::Lines | Key::Sides | Key::Zoom => {
            one(topic.number(Number::LENGTH))
        }
        Key::Padding => one(topic.numbers(Shape::Sides, Number::LENGTH, json!(0))),
        Key::Radius => one(topic.numbers(Shape::Corners, Number::LENGTH, json!(0))),
        Key::Gap => one(topic.numbers(Shape::Pair, Number::LENGTH, json!(0))),
        Key::Italic | Key::Underline | Key::Strike | Key::Wrap | Key::Clip | Key::Mask => {
            one(topic.switch(false))
        }
        Key::TextAlign => one(topic.pick(
            "left",
            options(&[
                ("left", "To the left"),
                ("center", "In the middle"),
                ("right", "To the right"),
                ("justify", "From side to side"),
            ]),
        )),
        _ => one(written(topic)),
    }
}

/// Whether a part is shown, which is the other way round in the file.
fn shown_or_not(topic: Topic) -> Cell {
    let mut cell = topic.clone().switch(false);
    if let Shows::Switch(on) = cell.shows {
        cell.shows = Shows::Switch(on.map(|on| !on));
    }
    let write = Rc::clone(&cell.write);
    cell.write = Rc::new(move |did| match did {
        Did::Switched(on) => topic.put_all(&json!(!on)),
        did => write(did),
    });
    cell
}

/// Anything else, the way the file has it.
fn written(topic: Topic) -> Cell {
    let now = topic.chosen.same(&topic.way, &Json::Null);
    let show = |value: &Json| match value {
        Json::Null => String::new(),
        Json::Array(all) if all.is_empty() => String::new(),
        Json::String(words) => words.clone(),
        own => own.to_string(),
    };
    let field = topic.field(now.as_ref(), show);
    topic.cell(Shows::Field(field), now.as_ref(), |topic, did| {
        let Did::Typed(words) = did else { return None };
        if words.trim().is_empty() {
            return topic.put_all(&Json::Null);
        }
        let own = serde_json::from_str(words).unwrap_or_else(|_| json!(words.trim()));
        topic.way.key.read(&own).ok()?;
        topic.put_all(&own)
    })
}

/// What each use says for itself, by the names the component gives.
fn parts(chosen: &Chosen) -> Vec<Cell> {
    let doc = chosen.doc();
    let Some(shown) = shown(doc, chosen.first()) else {
        return Vec::new();
    };
    let Some(Value::PropDefs(props)) = shown.layer.get(Key::Props) else {
        return Vec::new();
    };
    let own = props.0.iter().flat_map(|(name, def)| {
        let is_root = def.layer.as_id() == Some(shown.layer.id);
        let paths: Vec<Path> = chosen
            .ones
            .iter()
            .map(|one| {
                if is_root {
                    one.path.clone()
                } else {
                    one.path.join_all(&def.layer)
                }
            })
            .collect();
        let parts = chosen.others(&paths);
        // A variant without this part has nothing to say about it.
        if parts.ones.len() < paths.len() {
            return Vec::new();
        }
        let mut cells = by_key(&parts, def.key, &super::capital(name));
        for (at, cell) in cells.iter_mut().enumerate() {
            cell.id = format!("part.{name}.{at}").into();
            cell.room = Room::Whole;
        }
        cells
    });
    own.collect()
}

/// What a use of a component can say: first of all in the panel.
pub(super) fn of_use(chosen: &Chosen) -> Option<Section> {
    if chosen.ones.iter().any(|one| one.of.is_none()) {
        return None;
    }
    // Uses of different components have nothing in common here.
    let doc = chosen.doc();
    chosen.agree(|one| shown(doc, one).map(|own| own.layer.id))??;
    let mut cells = variants(chosen);
    cells.extend(parts(chosen));
    // The panel says what it is a use of above everything else.
    (!cells.is_empty()).then(|| Section::new("use", "", cells))
}

/// What a part of a component is called in a list of what uses can change.
fn spoken(doc: &Document, component: Id, def: &PropDef) -> String {
    let what = match def.key {
        Key::Text => "words",
        Key::Fill => "fill",
        Key::Hidden => "whether it is shown",
        Key::Of => "component",
        key => key.name(),
    };
    let path = &def.layer;
    if path.as_id() == Some(component) {
        return what.to_owned();
    }
    let name = if let Some(id) = path.as_id() {
        doc.layer(id).map(|layer| name_of(doc, layer))
    } else {
        let whole = expand(doc, path.first());
        let part = whole.as_ref().and_then(|whole| whole.find(path));
        part.map(|part| name_of(doc, &part.layer))
    };
    format!("{}: {what}", name.unwrap_or_else(|| "gone".to_owned()))
}

/// Gives a named part another name, also where uses say something for it.
fn renamed(doc: &Document, component: Id, from: &Name, to: &str) -> Option<Change> {
    let to: Name = to.trim().into();
    if to.is_empty() || to == *from {
        return None;
    }
    let layer = doc.layer(component)?;
    let Some(Value::PropDefs(props)) = layer.get(Key::Props) else {
        return None;
    };
    let mut all = (**props).clone();
    if all.get(&to).is_some() {
        let what = format!("There is a {to} already");
        return Some(Change::edit("Renamed a part", move |_| {
            Err(EditError::new(Why::Taken, what.clone()))
        }));
    }
    all.0.iter_mut().find(|(name, _)| name == from)?.0 = Arc::clone(&to);
    let from = Arc::clone(from);
    Some(Change::edit(
        format!("Renamed {from} to {to}"),
        move |draft| {
            let props = Value::PropDefs(all.clone().into());
            draft.set(&component.into(), Key::Props, Some(props))?;
            for user in draft.doc().uses_of(component) {
                let set = draft.doc().layer(user).and_then(|user| user.get(Key::Set));
                let Some(Value::Set(set)) = set else {
                    continue;
                };
                let mut own: SetValues = (**set).clone();
                if let Some(value) = own.0.remove(&from) {
                    own.0.insert(Arc::clone(&to), value);
                    draft.set(&user.into(), Key::Set, Some(Value::Set(own.into())))?;
                }
            }
            Ok(())
        },
    ))
}

/// What uses of a component can change.
fn promises(chosen: &Chosen, id: Id) -> Vec<Cell> {
    let doc = chosen.doc();
    let layer = doc.layer(id);
    let Some(Value::PropDefs(props)) = layer.and_then(|layer| layer.get(Key::Props)) else {
        return Vec::new();
    };
    let own = props.0.iter().map(|(name, def)| {
        let field = Field {
            text: Arc::clone(name),
            typed: Arc::clone(name),
            hint: spoken(doc, id, def).into(),
            ..Field::default()
        };
        let topic = chosen.topic(Key::Props, "", "name of the part");
        let own = Arc::clone(name);
        let mut cell = topic.cell(Shows::Field(field), None, move |topic, did| match did {
            Did::Typed(words) => renamed(topic.chosen.doc(), id, &own, words),
            Did::Removed => {
                let props = json!({ &*own: null });
                let keys = JsonMap::from_iter([("props".to_owned(), props)]);
                let what = format!("Stopped letting uses change {own}");
                Some(Change::edit(what, move |draft| {
                    draft.update(&id.into(), &keys)
                }))
            }
            _ => None,
        });
        cell.id = format!("props.{name}").into();
        cell.room = Room::Whole;
        cell.can_go = true;
        cell
    });
    own.collect()
}

/// What sets a variant apart from the others: a field for each axis.
fn sets_apart(chosen: &Chosen, id: Id) -> Vec<Cell> {
    let doc = chosen.doc();
    let Some(layer) = doc.layer(id) else {
        return Vec::new();
    };
    let Some(set) = doc.variant_set(layer) else {
        return Vec::new();
    };
    let Some(Value::VariantAxes(axes)) = set.get(Key::Variants) else {
        return Vec::new();
    };
    let own = variant(layer);
    let set = set.id;
    let cells = axes.0.iter().map(|(axis, _)| {
        let value = own.0.get(axis).cloned().unwrap_or_default();
        let field = Field {
            text: Arc::clone(&value),
            typed: value,
            ..Field::default()
        };
        let topic = chosen.topic(Key::Variant, super::capital(axis), "variant");
        let (axis, own) = (Arc::clone(axis), own.clone());
        let name = Arc::clone(&axis);
        let mut cell = topic.cell(Shows::Field(field), None, move |topic, did| {
            let Did::Typed(words) = did else { return None };
            let value: Name = words.trim().into();
            if value.is_empty() {
                return None;
            }
            let mut own = own.clone();
            own.0.insert(Arc::clone(&name), Arc::clone(&value));
            let layer = topic.chosen.doc().layer(set)?;
            let Some(Value::VariantAxes(axes)) = layer.get(Key::Variants) else {
                return None;
            };
            let mut axes = (**axes).clone();
            let values = axes.0.iter_mut().find(|(axis, _)| *axis == name)?;
            if !values.1.contains(&value) {
                values.1.push(value);
            }
            Some(Change::edit(
                "Changed what sets a variant apart",
                move |draft| {
                    let axes = Value::VariantAxes(axes.clone().into());
                    draft.set(&set.into(), Key::Variants, Some(axes))?;
                    let own = Value::Theme(own.clone().into());
                    draft.set(&id.into(), Key::Variant, Some(own))
                },
            ))
        });
        cell.id = format!("apart.{axis}").into();
        cell.room = Room::Whole;
        cell
    });
    cells.collect()
}

/// What there is to say about a component itself.
pub(super) fn of_component(chosen: &Chosen) -> Option<Section> {
    let one = chosen.single()?;
    let id = one.path.as_id()?;
    let layer = chosen.doc().layer(id)?;
    if !layer.is_component() {
        return None;
    }
    let mut cells = sets_apart(chosen, id);
    let own = promises(chosen, id);
    if own.is_empty() {
        let label = "Right-click a field of a layer in it to let each use change that";
        cells.push(chosen.topic(Key::Props, label, "component").note());
    }
    cells.extend(own);
    Some(Section::new("component", "What each use can change", cells))
}

#[cfg(test)]
#[path = "reuse_tests.rs"]
mod tests;
