//
//  Zoba
//  place.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Where layers are and how big: `Size and place`.

use std::{rc::Rc, sync::Arc};

use serde_json::{Value as Json, json};
use zoba_doc::Rect;
use zoba_file::{Bind, JsonMap, Key, Kind, LayoutMode, Pin, PinX, PinY, Size, Value};
use zoba_hand::Act;

use super::{
    Cell, Change, Did, Field, Offer, Room, Section, Shows,
    cells::{MIXED, Number, Topic, fitting, plain},
    chosen::{Chosen, One},
    several::Shape,
    way::Way,
};
use crate::number;

/// The sides something can be placed from, each with what it is called.
const PINS: [(&str, &str); 9] = [
    ("top-left", "From the top left"),
    ("top-center", "From the top"),
    ("top-right", "From the top right"),
    ("middle-left", "From the left"),
    ("middle-center", "From the middle"),
    ("middle-right", "From the right"),
    ("bottom-left", "From the bottom left"),
    ("bottom-center", "From the bottom"),
    ("bottom-right", "From the bottom right"),
];

/// Which of [`PINS`] a pin is.
fn pin_at(pin: Pin) -> usize {
    let x = match pin.x {
        PinX::Left => 0,
        PinX::Center => 1,
        PinX::Right => 2,
    };
    let y = match pin.y {
        PinY::Top => 0,
        PinY::Middle => 1,
        PinY::Bottom => 2,
    };
    y * 3 + x
}

/// One of the four numbers of a box.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Edge {
    X,
    Y,
    W,
    H,
}

impl Edge {
    const fn key(self) -> Key {
        match self {
            Self::X => Key::X,
            Self::Y => Key::Y,
            Self::W => Key::W,
            Self::H => Key::H,
        }
    }

    const fn names(self) -> (&'static str, &'static str) {
        match self {
            Self::X => ("X", "place across"),
            Self::Y => ("Y", "place down"),
            Self::W => ("W", "width"),
            Self::H => ("H", "height"),
        }
    }

    /// The least and the most it can be made.
    const fn limits(self) -> (Key, Key) {
        match self {
            Self::X | Self::W => (Key::MinW, Key::MaxW),
            Self::Y | Self::H => (Key::MinH, Key::MaxH),
        }
    }

    const fn is_size(self) -> bool {
        matches!(self, Self::W | Self::H)
    }

    const fn of(self, rect: &Rect) -> f64 {
        match self {
            Self::X => rect.x,
            Self::Y => rect.y,
            Self::W => rect.w,
            Self::H => rect.h,
        }
    }

    fn put(self, rect: Rect, value: f64) -> Rect {
        match self {
            Self::X => Rect { x: value, ..rect },
            Self::Y => Rect { y: value, ..rect },
            Self::W => Rect {
                w: value.max(0.0),
                ..rect
            },
            Self::H => Rect {
                h: value.max(0.0),
                ..rect
            },
        }
    }
}

/// How a layer says how wide or tall it is.
#[derive(Clone, Debug, PartialEq)]
enum Said {
    Hug,
    Fill,
    /// A variable, by the way it is written.
    Var(Json),
    /// A number, or nothing where only its size can be shown.
    Number,
}

fn said(one: &One, edge: Edge) -> Said {
    if !edge.is_size() {
        return match one.layer.get(edge.key()) {
            Some(value @ Value::Number(Bind::Var(_))) => Said::Var(value.to_json()),
            _ => Said::Number,
        };
    }
    let hugs = one.of.is_some() || matches!(one.kind, Kind::Frame | Kind::Text | Kind::Note);
    match one.size(edge.key()) {
        Some(Size::Fill) => Said::Fill,
        Some(Size::Is(Bind::Var(name))) => Said::Var(json!(format!("${name}"))),
        Some(Size::Hug) => Said::Hug,
        None if hugs => Said::Hug,
        Some(Size::Is(Bind::Is(_))) | None => Said::Number,
    }
}

/// A field for one of the four numbers.
fn edge(chosen: &Chosen, edge: Edge) -> Cell {
    let (label, about) = edge.names();
    let topic = chosen.topic(edge.key(), label, about);
    let topic = topic.following("number");
    let shown = |one: &One| chosen.rect(one).map(|rect| edge.of(&rect));
    let same = chosen.agree(|one| {
        // They are the same when nobody could tell them apart.
        let shown = shown(one).map(number::show);
        (said(one, edge), shown)
    });
    let is_off = !edge.is_size() && chosen.ones.iter().any(|one| chosen.flows(one))
        || chosen.ones.iter().all(|one| shown(one).is_none());
    let field = match &same {
        None => Field {
            text: MIXED.into(),
            is_mixed: true,
            ..Field::default()
        },
        Some((said, shown)) => {
            let shown = shown.clone().unwrap_or_default();
            let word = match said {
                Said::Hug => Some("Hug"),
                Said::Fill => Some("Fill"),
                Said::Var(_) | Said::Number => None,
            };
            match (word, said) {
                (Some(word), _) => Field {
                    text: word.into(),
                    typed: word.into(),
                    hint: shown.into(),
                    ..Field::default()
                },
                (_, Said::Var(value)) => topic.field(Some(value), |value| {
                    value.as_f64().map_or_default(number::show)
                }),
                _ => Field {
                    text: shown.as_str().into(),
                    typed: shown.into(),
                    ..Field::default()
                },
            }
        }
    };
    let field = Field {
        is_off,
        step: Some(1.0),
        ..field
    };
    let now = same.and_then(|(said, _)| match said {
        Said::Var(value) => Some(value),
        _ => None,
    });
    let mut cell = topic.cell(Shows::Field(field), now.as_ref(), move |topic, did| {
        write_edge(topic, edge, did)
    });
    if edge.is_size() {
        let chosen = chosen.clone();
        cell.offers = Some(Rc::new(move |words| fitting(offers(&chosen, edge), words)));
    }
    cell
}

/// The field for one of `x`, `y`, `w` and `h`.
pub(super) fn side(chosen: &Chosen, key: Key) -> Cell {
    let own = match key {
        Key::X => Edge::X,
        Key::Y => Edge::Y,
        Key::H => Edge::H,
        _ => Edge::W,
    };
    edge(chosen, own)
}

/// The boxes of all layers with one number changed.
fn resized(chosen: &Chosen, edge: Edge, change: impl Fn(f64) -> Option<f64>) -> Option<Change> {
    let all = chosen.ones.iter().filter_map(|one| {
        let rect = chosen.rect(one)?;
        Some((one, rect))
    });
    let all = all.map(|(one, rect)| {
        let to = change(edge.of(&rect))?;
        Some((one.path.clone(), edge.put(rect, to)))
    });
    let all: Vec<_> = all.collect::<Option<_>>()?;
    (!all.is_empty()).then_some(Change::Put(all))
}

/// A limit somebody typed where the size goes, such as `max 400`.
fn limit(edge: Edge, words: &str) -> Option<(Key, &str)> {
    let (least, most) = edge.limits();
    let own = words.strip_prefix("min").map(|rest| (least, rest));
    own.or_else(|| words.strip_prefix("max").map(|rest| (most, rest)))
}

fn write_edge(topic: &Topic, edge: Edge, did: &Did) -> Option<Change> {
    let chosen = &topic.chosen;
    let words = match did {
        Did::By(by) => return resized(chosen, edge, |now| Some(now + by)),
        Did::Typed(words) => words.trim(),
        _ => return None,
    };
    if let Some(name) = topic.named(words) {
        return topic.put_all(&topic.way.follow(&name));
    }
    if edge.is_size() {
        let small = words.to_lowercase();
        match small.as_str() {
            "" => return topic.put_all(&Json::Null),
            "fill" => return topic.put_all(&json!("fill")),
            "hug" | "fit" | "auto" => return topic.put_all(&json!("hug")),
            _ => {}
        }
        if let Some((key, words)) = limit(edge, &small) {
            let limit = Topic {
                way: key.into(),
                ..topic.clone()
            };
            return limit.put_all(&plain(number::read(words, None)?.max(0.0)));
        }
    }
    let change = |now| number::read(words, Some(now));
    settled(chosen, edge, change).or_else(|| resized(chosen, edge, change))
}

/// What hugs or fills, or follows a variable, and should be as big as it is
/// now from now on. Its box doesn't change, only what it says.
fn settled(chosen: &Chosen, edge: Edge, change: impl Fn(f64) -> Option<f64>) -> Option<Change> {
    if !edge.is_size() {
        return None;
    }
    let mut each = Vec::new();
    for one in chosen.ones.iter() {
        let now = edge.of(&chosen.rect(one)?);
        let is_still = (change(now)? - now).abs() < 0.005;
        if !is_still || one.kind == Kind::Group {
            return None;
        }
        let size = (edge.key().name().to_owned(), plain(now));
        each.push((one.path.clone(), JsonMap::from_iter([size])));
    }
    let says_more = |one: &One| said(one, edge) != Said::Number;
    let thing = Arc::from(format!("the {}", edge.names().1));
    let any = chosen.ones.iter().any(says_more);
    any.then_some(Change::Keys { thing, each })
}

/// What a width or height can be besides a number.
fn offers(chosen: &Chosen, edge: Edge) -> Vec<Offer> {
    let own = |title: &str, note: &str, words: &str| Offer {
        title: title.into(),
        note: note.into(),
        words: words.into(),
        swatch: None,
    };
    let mut all = Vec::new();
    let is_inside = |one: &One| chosen.around(one).is_some() && one.kind != Kind::Group;
    if chosen.ones.iter().all(is_inside) {
        all.push(own("Fill", "the room there is", "fill"));
    }
    let hugs =
        |one: &One| one.of.is_some() || matches!(one.kind, Kind::Frame | Kind::Text | Kind::Note);
    if chosen.ones.iter().all(hugs) {
        all.push(own("Hug", "what is in it", "hug"));
    }
    let now = chosen.rect(chosen.first()).map(|rect| edge.of(&rect));
    let now = now.map_or_default(number::show);
    if now.is_empty() {
        return all;
    }
    all.push(own("Stay this size", &now, &now));
    let (least, most) = match edge {
        Edge::W | Edge::X => ("Never narrower than now", "Never wider than now"),
        Edge::H | Edge::Y => ("Never shorter than now", "Never taller than now"),
    };
    if chosen.ones.iter().all(|one| one.kind != Kind::Group) {
        all.push(own(least, &now, &format!("min {now}")));
        all.push(own(most, &now, &format!("max {now}")));
    }
    all
}

/// From which sides layers in a frame are placed.
fn pin(chosen: &Chosen) -> Cell {
    let own = |one: &One| match one.layer.get(Key::Pin) {
        Some(Value::Pin(pin)) => pin_at(*pin),
        _ => 0,
    };
    let shows = Shows::Pick {
        now: chosen.agree(own),
        options: PINS.iter().map(|(_, title)| (*title).into()).collect(),
    };
    let topic = chosen.topic(Key::Pin, "", "side it is placed from");
    let mut cell = topic.cell(shows, None, |_, did| match did {
        Did::Chose(at) => Some(Change::Pin(PINS.get(*at)?.0)),
        _ => None,
    });
    cell.room = Room::Whole;
    cell
}

/// How many columns or rows of a grid they cover.
fn cover(chosen: &Chosen, at: usize) -> Cell {
    let (label, about) = [("Columns", "number of columns"), ("Rows", "number of rows")][at];
    let topic = chosen.topic(Way::from(Key::Span).item(at), label, about);
    let mut cell = topic.number(Number::COUNT);
    let write = Rc::clone(&cell.write);
    cell.write = Rc::new(move |did| match did {
        // There is always one of them.
        Did::Typed(words) if words.trim().is_empty() => write(&Did::Typed("1".to_owned())),
        did => write(did),
    });
    cell
}

/// Whether the layout around them places them.
fn place(chosen: &Chosen) -> Cell {
    let shows = Shows::Switch(chosen.agree(|one| chosen.flows(one)));
    let topic = chosen.topic(Key::Place, "Placed by the layout", "place");
    let mut cell = topic.cell(shows, None, |topic, did| {
        let Did::Switched(on) = did else { return None };
        if *on {
            let own = [("place", Json::Null), ("pin", Json::Null)];
            let keys = own.map(|(key, value)| (key.to_owned(), value));
            return topic.keys(|_| Some(JsonMap::from_iter(keys.clone())));
        }
        // It stays where it was.
        topic.keys(|one| {
            let rect = topic.chosen.rect(one)?;
            let own = [
                ("place", json!("free")),
                ("x", plain(rect.x)),
                ("y", plain(rect.y)),
            ];
            Some(
                own.map(|(key, value)| (key.to_owned(), value))
                    .into_iter()
                    .collect(),
            )
        })
    });
    cell.room = Room::Whole;
    cell
}

/// Buttons that line layers up.
fn line_up(chosen: &Chosen) -> Option<Cell> {
    let count = chosen.ones.len();
    let is_inside = chosen.around(chosen.first()).is_some();
    let is_held = chosen.ones.iter().any(|one| chosen.flows(one));
    if is_held || (count == 1 && !is_inside) {
        return None;
    }
    let mut acts = vec![
        Act::AlignLeft,
        Act::AlignCenter,
        Act::AlignRight,
        Act::AlignTop,
        Act::AlignMiddle,
        Act::AlignBottom,
    ];
    if count > 2 {
        acts.extend([Act::SpaceAcross, Act::SpaceDown]);
    }
    let topic = chosen.topic(Key::X, "", "lining up");
    let mut cell = topic.cell(Shows::Acts(acts.clone()), None, move |_, did| match did {
        Did::Chose(at) => Some(Change::Act(*acts.get(*at)?)),
        _ => None,
    });
    cell.id = "line-up".into();
    cell.room = Room::Whole;
    Some(cell)
}

pub(super) fn section(chosen: &Chosen) -> Section {
    let mut cells = Vec::new();
    cells.extend(line_up(chosen));
    cells.extend([Edge::X, Edge::Y, Edge::W, Edge::H].map(|own| edge(chosen, own)));
    for (key, label, about) in [
        (Key::MinW, "At least", "least width"),
        (Key::MaxW, "At most", "most width"),
        (Key::MinH, "At least", "least height"),
        (Key::MaxH, "At most", "most height"),
    ] {
        let topic = chosen.topic(key, label, about);
        if topic.is_said() {
            cells.push(topic.number(Number::LENGTH));
        }
    }
    let turn = Number {
        unit: "°",
        turns: true,
        ..Number::default()
    };
    cells.push(chosen.topic(Key::Rotate, "R", "angle").number(turn));
    if let Some(topic) = chosen.fitting(Key::Radius, "Corner", "corner radius") {
        cells.push(topic.numbers(Shape::Corners, Number::LENGTH, json!(0)));
    }
    let around = chosen.agree(|one| chosen.around(one)).flatten();
    match around {
        Some(LayoutMode::Free) | None => {
            if chosen.ones.iter().all(|one| chosen.around(one).is_some()) {
                cells.push(pin(chosen));
            }
        }
        Some(mode) => {
            cells.push(place(chosen));
            if chosen.ones.iter().all(|one| !chosen.flows(one)) {
                cells.push(pin(chosen));
            } else if mode == LayoutMode::Grid {
                cells.extend([cover(chosen, 0), cover(chosen, 1)]);
            }
        }
    }
    Section {
        id: "place",
        title: Arc::from("Size and place"),
        adds: Vec::new(),
        cells,
    }
}

#[cfg(test)]
#[path = "place_tests.rs"]
mod tests;
