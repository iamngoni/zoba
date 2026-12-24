//
//  Zoba
//  given.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What scripts and shaders are given. Each says what it takes in its own
//! words, and gets a field for all of it.

use std::{cell::RefCell, collections::HashMap, rc::Rc, sync::Arc};

use serde_json::{Value as Json, json};
use zoba_draw::{InputKind, shader_inputs};
use zoba_file::{Asset, AssetData, AssetId, Input, Name};
use zoba_hand::name_of;
use zoba_script::{Header, ScriptInputKind};

use super::{
    Cell, Did, Offer, Room, Shows,
    cells::{Number, Topic, fitting, plain},
    chosen::Chosen,
    coats::stem,
    several::Shape,
    way::Way,
};

/// More than this many are forgotten, because each change of a script counts
/// as another one.
const MOST: usize = 64;

/// Something a script or shader takes.
#[derive(Clone, Debug, PartialEq)]
struct Given {
    name: Arc<str>,
    label: Arc<str>,
    about: Arc<str>,
    kind: GivenKind,
    /// What it is when nobody says.
    usual: Json,
    /// The variable that says so, in a design that has it.
    follows: Option<Name>,
}

#[derive(Clone, Debug, PartialEq)]
enum GivenKind {
    Number { least: f64, most: f64, step: f64 },
    Numbers(Shape),
    Toggle,
    Color,
    Text,
    Choice(Rc<[(Arc<str>, Arc<str>)]>),
    Picture,
    Component,
}

type Takes = Rc<[Given]>;

thread_local! {
    /// What was read last, by the source. Reading a shader means building it.
    static READ: RefCell<HashMap<Arc<str>, Takes>> = RefCell::default();
}

/// `someName` and `some_name` the way people write them.
fn spoken(name: &str) -> String {
    let mut words = String::new();
    for letter in name.chars() {
        if letter == '_' || letter == '-' {
            words.push(' ');
        } else if letter.is_uppercase() && !words.is_empty() {
            words.push(' ');
            words.extend(letter.to_lowercase());
        } else {
            words.push(letter);
        }
    }
    super::capital(words.trim())
}

fn usual(input: Option<&Input>) -> Json {
    match input {
        Some(Input::Number(value)) => plain(value.get()),
        Some(Input::Toggle(on)) => json!(on),
        Some(Input::Text(words)) => json!(**words),
        Some(Input::Numbers(all)) => all.iter().map(|value| plain(value.get())).collect(),
        Some(Input::Var(_)) | None => Json::Null,
    }
}

fn of_shader(source: &str) -> Vec<Given> {
    let inputs = shader_inputs(source).unwrap_or_default();
    let own = inputs.into_iter().map(|input| Given {
        about: input.label.to_lowercase().into(),
        label: input.label.into(),
        kind: match input.kind {
            InputKind::Number { min, max, whole } => GivenKind::Number {
                least: min.map_or(f64::NEG_INFINITY, f64::from),
                most: max.map_or(f64::INFINITY, f64::from),
                step: if whole { 1.0 } else { step(min, max) },
            },
            InputKind::Toggle => GivenKind::Toggle,
            InputKind::Color { .. } => GivenKind::Color,
            InputKind::Numbers(count) => GivenKind::Numbers(Shape::Exactly(count)),
            InputKind::Picture => GivenKind::Picture,
        },
        usual: usual(input.default.as_ref()),
        follows: None,
        name: input.name,
    });
    own.collect()
}

/// How far one press of an arrow key goes: about a hundredth of the way.
fn step(min: Option<f32>, max: Option<f32>) -> f64 {
    let (Some(min), Some(max)) = (min, max) else {
        return 0.1;
    };
    match f64::from(max - min) {
        way if way > 20.0 => 1.0,
        way if way > 2.0 => 0.1,
        _ => 0.01,
    }
}

fn of_script(source: &str) -> Vec<Given> {
    let header = Header::read(source).unwrap_or_default();
    let own = header.inputs.into_iter().map(|input| {
        let label = spoken(&input.name);
        let about = if input.about.is_empty() {
            label.to_lowercase()
        } else {
            input.about
        };
        Given {
            label: label.into(),
            about: about.into(),
            kind: match input.kind {
                ScriptInputKind::Number { min, max, step } => GivenKind::Number {
                    least: min.unwrap_or(f64::NEG_INFINITY),
                    most: max.unwrap_or(f64::INFINITY),
                    step: step.unwrap_or(1.0),
                },
                ScriptInputKind::Numbers => GivenKind::Numbers(Shape::List),
                ScriptInputKind::Text => GivenKind::Text,
                ScriptInputKind::Toggle => GivenKind::Toggle,
                ScriptInputKind::Color => GivenKind::Color,
                ScriptInputKind::Picture => GivenKind::Picture,
                ScriptInputKind::Component => GivenKind::Component,
                ScriptInputKind::Choice(words) => {
                    let own = words.iter();
                    let own = own.map(|word| (Arc::from(&**word), spoken(word).into()));
                    GivenKind::Choice(own.collect())
                }
            },
            usual: usual(input.fallback.as_ref().or(input.default.as_ref())),
            follows: match input.default {
                Some(Input::Var(name)) => Some(name),
                _ => None,
            },
            name: input.name,
        }
    });
    own.collect()
}

/// What a script or shader takes.
fn takes(asset: &Asset, is_shader: bool) -> Takes {
    let AssetData::Text(source) = &asset.data else {
        return Rc::default();
    };
    if let Some(known) = READ.with_borrow(|read| read.get(source).cloned()) {
        return known;
    }
    let own = if is_shader {
        of_shader(source)
    } else {
        of_script(source)
    };
    let takes: Takes = own.into();
    READ.with_borrow_mut(|read| {
        if read.len() >= MOST {
            read.clear();
        }
        read.insert(Arc::clone(source), Rc::clone(&takes));
    });
    takes
}

/// The pictures of a design.
fn pictures(chosen: &Chosen) -> Vec<Offer> {
    let all = chosen.doc().assets();
    let own = all.filter(|asset| asset.mime.starts_with("image/"));
    let mut own: Vec<Offer> = own
        .map(|asset| Offer {
            title: stem(asset.id.as_str()).into(),
            note: asset
                .size
                .map_or_default(|(w, h)| format!("{w} × {h}"))
                .into(),
            words: asset.id.as_str().into(),
            swatch: None,
        })
        .collect();
    own.sort_by(|one, other| one.title.cmp(&other.title));
    own
}

/// The components of a design and its libraries.
fn components(chosen: &Chosen) -> Vec<Offer> {
    let doc = chosen.doc();
    let own = doc.components().into_iter().map(|layer| Offer {
        title: name_of(doc, layer).into(),
        note: "".into(),
        words: layer.id.to_string().into(),
        swatch: None,
    });
    let borrowed = doc.linked().iter().flat_map(|(library, linked)| {
        let own = linked.components().into_iter();
        own.map(move |layer| Offer {
            title: name_of(linked, layer).into(),
            note: Arc::clone(library),
            words: format!("{library}:{}", layer.id).into(),
            swatch: None,
        })
    });
    own.chain(borrowed).collect()
}

/// Something that is taken from a list, by what it is called there.
fn listed(topic: Topic, usual: &Json, all: fn(&Chosen) -> Vec<Offer>) -> Cell {
    let now = topic.chosen.same(&topic.way, usual);
    let offers = all(&topic.chosen);
    let show = |value: &Json| {
        let own = value.as_str().unwrap_or_default();
        let known = offers.iter().find(|offer| *offer.words == *own);
        known.map_or_else(|| stem(own).to_owned(), |offer| offer.title.to_string())
    };
    let field = topic.field(now.as_ref(), show);
    let chosen = topic.chosen.clone();
    let mut cell = topic.cell(Shows::Field(field), now.as_ref(), move |topic, did| {
        let Did::Typed(words) = did else { return None };
        if words.trim().is_empty() {
            return topic.put_all(&Json::Null);
        }
        // Its ID, or the first that is called something like it.
        let offers = all(&topic.chosen);
        let known = offers.iter().find(|offer| *offer.words == *words.trim());
        let own = known.map(|offer| Arc::clone(&offer.words));
        let own = own.or_else(|| Some(Arc::clone(&fitting(offers, words).first()?.words)))?;
        topic.put_all(&json!(*own))
    });
    cell.offers = Some(Rc::new(move |words| fitting(all(&chosen), words)));
    cell.room = Room::Whole;
    cell
}

/// A component, by its name.
pub(super) fn component(topic: Topic) -> Cell {
    listed(topic, &Json::Null, components)
}

/// A cell for everything that a script or shader takes. `way` leads to what
/// it is given.
pub(super) fn cells(chosen: &Chosen, asset: &str, way: &Way, is_shader: bool) -> Vec<Cell> {
    let id = asset.parse::<AssetId>().ok();
    let asset = id.and_then(|id| chosen.doc().asset_anywhere(&id).cloned());
    let takes = asset.map_or_else(Takes::default, |asset| takes(&asset, is_shader));
    let own = takes.iter().map(|given| {
        let way = way.named(Arc::clone(&given.name));
        let topic = chosen.topic(way, Arc::clone(&given.label), Arc::clone(&given.about));
        let followed = given.follows.as_ref();
        let followed = followed.and_then(|name| chosen.follow(chosen.first(), name));
        let usual = followed.unwrap_or_else(|| given.usual.clone());
        let mut cell = match &given.kind {
            GivenKind::Number { least, most, step } => topic.number(Number {
                usual: usual.as_f64().unwrap_or_default(),
                least: *least,
                most: *most,
                step: *step,
                ..Number::default()
            }),
            GivenKind::Numbers(shape) => topic.numbers(*shape, Number::default(), usual),
            GivenKind::Toggle => topic.switch(usual.as_bool().unwrap_or_default()),
            GivenKind::Color => {
                let own = usual.as_str().and_then(|own| own.parse().ok());
                topic.color(own.unwrap_or(zoba_file::Color::BLACK))
            }
            GivenKind::Text => topic.words(usual.as_str().unwrap_or_default()),
            GivenKind::Choice(words) => {
                topic.pick(usual.as_str().unwrap_or_default(), Rc::clone(words))
            }
            GivenKind::Picture => listed(topic, &usual, pictures),
            GivenKind::Component => component(topic),
        };
        // Their names can be long.
        cell.room = Room::Whole;
        cell
    });
    own.collect()
}

#[cfg(test)]
#[path = "given_tests.rs"]
mod tests;
