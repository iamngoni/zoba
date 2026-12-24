//
//  Zoba
//  kinds.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What only some kinds of layers have, and what all of them have: how solid
//! they are, their theme and what is noted about them.

use std::{rc::Rc, sync::Arc};

use serde_json::{Value as Json, json};
use zoba_draw::find_icons;
use zoba_file::{Blend, Device, Key, Kind, Pack, Value};
use zoba_hand::Act;

use super::{
    Cell, Change, Did, Offer, Room, Section, Shows,
    cells::{Number, Topic, options},
    chosen::{Chosen, One},
    coats::stem,
    given,
    several::Shape,
    way::Way,
};

/// The most icons a field offers at a time.
const MOST: usize = 60;

const PACKS: &[(&str, &str)] = &[
    ("lucide", "Lucide"),
    ("phosphor", "Phosphor"),
    ("feather", "Feather"),
    ("material-rounded", "Material, rounded"),
    ("material-outlined", "Material, outlined"),
    ("material-sharp", "Material, sharp"),
];

const JOINS: &[(&str, &str)] = &[
    ("", "Not joined"),
    ("union", "United"),
    ("subtract", "The first, less the others"),
    ("intersect", "Only where all overlap"),
    ("exclude", "Without what overlaps"),
];

const RULES: &[(&str, &str)] = &[
    ("nonzero", "Filled where it overlaps"),
    ("evenodd", "Hollow where it overlaps"),
];

/// Words of the file the way people write them.
fn spoken(word: &str) -> String {
    super::capital(&word.replace('-', " "))
}

fn section(id: &'static str, title: impl Into<Arc<str>>, cells: Vec<Cell>) -> Section {
    Section {
        id,
        title: title.into(),
        adds: Vec::new(),
        cells,
    }
}

fn whole(mut cell: Cell) -> Cell {
    cell.room = Room::Whole;
    cell
}

/// The name of an icon, with those that fit what is typed.
pub(super) fn icon_name(topic: Topic) -> Cell {
    let pack = topic.chosen.agree(|one| match one.layer.get(Key::Pack) {
        Some(Value::Pack(pack)) => *pack,
        _ => Pack::Lucide,
    });
    let mut cell = topic.words("");
    cell.offers = Some(Rc::new(move |words| {
        let found = find_icons(words, pack, MOST).into_iter();
        let own = found.map(|icon| Offer {
            title: icon.name.into(),
            note: spoken(icon.pack.word()).into(),
            words: icon.name.into(),
            swatch: None,
        });
        own.collect()
    }));
    cell
}

fn icon(chosen: &Chosen) -> Section {
    let mut cells = vec![icon_name(chosen.topic(Key::Icon, "", "icon"))];
    let pack = chosen.topic(Key::Pack, "", "collection");
    cells.push(whole(pack.pick("lucide", options(PACKS))));
    let weight = chosen.topic(Key::Weight, "Weight", "weight");
    cells.push(weight.number(Number {
        usual: 400.0,
        least: 1.0,
        most: 1000.0,
        step: 100.0,
        ..Number::default()
    }));
    section("icon", "Icon", cells)
}

/// Whether its shapes are joined, and how.
fn joined(chosen: &Chosen) -> Section {
    const ACTS: [Act; 4] = [Act::Union, Act::Subtract, Act::Intersect, Act::Exclude];
    let topic = chosen.topic(Key::Combine, "", "joining");
    let mut cell = topic.clone().pick("", options(JOINS));
    cell.write = Rc::new(move |did| {
        let Did::Chose(at) = did else { return None };
        match at.checked_sub(1) {
            Some(at) => Some(Change::Act(*ACTS.get(at)?)),
            None => topic.put_all(&Json::Null),
        }
    });
    section("group", "Shapes in it", vec![whole(cell)])
}

fn web(chosen: &Chosen) -> Section {
    let all = Device::ALL.iter();
    let devices = all.map(|own| (Arc::from(own.word()), spoken(own.word()).into()));
    let zoom = Number {
        least: 0.1,
        most: 10.0,
        step: 10.0,
        ..Number::SHARE
    };
    let cells = vec![
        chosen.topic(Key::Url, "", "address").words(""),
        whole(
            chosen
                .topic(Key::Device, "", "device")
                .pick("desktop", devices.collect()),
        ),
        chosen.topic(Key::Zoom, "Zoom", "zoom").number(zoom),
        chosen.topic(Key::Scroll, "Scrolled", "scrolling").numbers(
            Shape::Exactly(2),
            Number::LENGTH,
            json!([0, 0]),
        ),
    ];
    section("web", "Web page", cells)
}

fn script(chosen: &Chosen) -> Option<Section> {
    let asset = |one: &One| match one.layer.get(Key::Asset) {
        Some(Value::Asset(asset)) => Some(asset.as_str().to_owned()),
        _ => None,
    };
    let own = chosen.agree(asset)??;
    let mut cells = given::cells(chosen, &own, &Way::from(Key::Inputs), false);
    let clip = chosen.topic(Key::Clip, "Clip", "cutting off");
    cells.push(clip.switch(false).half());
    Some(section("script", spoken(stem(&own)), cells))
}

/// What only this kind of layer has.
pub(super) fn of_its_own(chosen: &Chosen) -> Option<Section> {
    let kind = chosen.agree(|one| one.kind.clone())?;
    match kind {
        Kind::Icon => Some(icon(chosen)),
        Kind::Group => Some(joined(chosen)),
        Kind::Web => Some(web(chosen)),
        Kind::Script => script(chosen),
        Kind::Ellipse => {
            let arc = chosen.topic(Key::Arc, "From, round", "part of the ellipse");
            let hole = chosen.topic(Key::Hole, "Hollow", "hollow part");
            let cells = vec![
                whole(arc.numbers(
                    Shape::Exactly(2),
                    Number {
                        unit: "°",
                        ..Number::default()
                    },
                    json!([0, 360]),
                )),
                hole.number(Number::SHARE.usually(0.0)),
            ];
            Some(section("ellipse", "Shape", cells))
        }
        Kind::Polygon => {
            let sides = chosen.topic(Key::Sides, "Sides", "number of sides");
            let sides = sides.number(Number {
                usual: 3.0,
                least: 3.0,
                most: 100.0,
                ..Number::COUNT
            });
            Some(section("polygon", "Shape", vec![sides]))
        }
        Kind::Path => {
            let rule = chosen.topic(Key::Rule, "", "overlapping");
            let rule = whole(rule.pick("nonzero", options(RULES)));
            Some(section("path", "Shape", vec![rule]))
        }
        Kind::Note => {
            let words = chosen.topic(Key::Text, "", "words").words("");
            Some(section("note", "Note", vec![long(words)]))
        }
        _ => None,
    }
}

/// A field with room for several lines.
fn long(mut cell: Cell) -> Cell {
    if let Shows::Field(field) = &cell.shows {
        cell.shows = Shows::Words(field.clone());
    }
    cell
}

/// How something mixes with what is below it.
pub(super) fn blend(topic: Topic) -> Cell {
    let blends = Blend::ALL.iter();
    let blends = blends.map(|own| (Arc::from(own.word()), spoken(own.word()).into()));
    topic.pick("normal", blends.collect())
}

/// How solid they are, and how they mix with what is below.
pub(super) fn solid(chosen: &Chosen) -> Section {
    let mut cells = vec![
        chosen
            .topic(Key::Opacity, "Opacity", "opacity")
            .number(Number::SHARE),
        blend(chosen.topic(Key::Blend, "", "mixing with what is below")),
    ];
    let mask = chosen.topic(Key::Mask, "Shows others only where it is", "mask");
    if mask.is_said() {
        cells.push(mask.switch(false));
    }
    section("solid", "Layer", cells)
}

/// The theme it and everything in it is shown in.
pub(super) fn theme(chosen: &Chosen) -> Option<Section> {
    let axes = chosen.doc().axes();
    let cells: Vec<Cell> = axes
        .iter()
        .filter(|axis| axis.values.len() > 1)
        .map(|axis| {
            let way = Way::from(Key::Theme).named(Arc::clone(&axis.name));
            let topic = chosen.topic(way, spoken(&axis.name), "theme");
            let first = (Arc::from(""), Arc::from("As around it"));
            let values = axis.values.iter();
            let values = values.map(|own| (Arc::clone(own), spoken(own).into()));
            let mut cell = topic
                .clone()
                .pick("", std::iter::once(first).chain(values).collect());
            let write = Rc::clone(&cell.write);
            cell.write = Rc::new(move |did| match did {
                Did::Chose(0) => topic.put_all(&Json::Null),
                did => write(did),
            });
            whole(cell)
        })
        .collect();
    let holds = |one: &One| one.of.is_some() || matches!(one.kind, Kind::Frame | Kind::Group);
    let is_said = chosen.topic(Key::Theme, "", "").is_said();
    let is_wanted = is_said || chosen.ones.iter().all(holds);
    (is_wanted && !cells.is_empty()).then(|| section("theme", "Theme", cells))
}

/// A note about it for agents.
pub(super) fn about(chosen: &Chosen) -> Section {
    let topic = chosen.topic(Key::About, "", "note for agents");
    let cell = long(topic.words(""));
    section("about", "Note for agents", vec![cell])
}

#[cfg(test)]
#[path = "kinds_tests.rs"]
mod tests;
