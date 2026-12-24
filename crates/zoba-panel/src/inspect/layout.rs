//
//  Zoba
//  layout.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! How a frame places what is in it: `Layout`.

use std::{rc::Rc, sync::Arc};

use serde_json::{Value as Json, json};
use zoba_file::{JsonMap, Key, Kind, LayoutMode};
use zoba_hand::Act;
use zoba_view::Axis;

use super::{
    Cell, Change, Did, Pick, Room, Section, Shows, Spots,
    cells::{MIXED, Number, Topic, options, plain},
    chosen::{Chosen, One},
    several::Shape,
};

const MODES: &[(&str, &str)] = &[
    ("free", "Free"),
    ("row", "Row"),
    ("column", "Column"),
    ("grid", "Grid"),
];

/// Along the layout: the word of the file, what it is called in a menu, and
/// what is said about a row and about a column.
const ALONG: [(&str, &str, &str, &str); 6] = [
    ("start", "At the start", "", ""),
    ("center", "In the middle", "in the middle", "in the middle"),
    ("end", "At the end", "at the right", "at the bottom"),
    ("between", "Spread out", "spread out", "spread out"),
    (
        "around",
        "Spread out, half a space at the ends",
        "spread around",
        "spread around",
    ),
    (
        "evenly",
        "Spread out evenly",
        "spread evenly",
        "spread evenly",
    ),
];

/// Across it.
const ACROSS: [(&str, &str, &str, &str); 5] = [
    ("start", "At the start", "Top", "Left"),
    ("center", "Centre", "Centre", "Centre"),
    ("end", "At the end", "Bottom", "Right"),
    (
        "stretch",
        "As large as there is room",
        "Stretched",
        "Stretched",
    ),
    ("baseline", "Text on one line", "Text on one line", "Left"),
];

const ALONG_TITLES: &[&str] = &[
    ALONG[0].1, ALONG[1].1, ALONG[2].1, ALONG[3].1, ALONG[4].1, ALONG[5].1,
];
const ACROSS_TITLES: &[&str] = &[
    ACROSS[0].1,
    ACROSS[1].1,
    ACROSS[2].1,
    ACROSS[3].1,
    ACROSS[4].1,
];

/// Which way the layout goes.
fn mode(chosen: &Chosen) -> Cell {
    let topic = chosen.topic(Key::Layout, "", "layout");
    let is_own = chosen
        .ones
        .iter()
        .all(|one| one.kind == Kind::Frame && one.of.is_none() && one.path.as_id().is_some());
    let was_free = chosen
        .ones
        .iter()
        .all(|one| one.layout() == LayoutMode::Free);
    let mut cell = topic.pick("free", options(MODES));
    let write = Rc::clone(&cell.write);
    let is_one = chosen.ones.len() == 1;
    cell.write = Rc::new(move |did| match did {
        // Where the layers are now says in which order they go.
        Did::Chose(1) if is_own && is_one && was_free => Some(Change::Lay(Some(Axis::Across))),
        Did::Chose(2) if is_own && is_one && was_free => Some(Change::Lay(Some(Axis::Down))),
        Did::Chose(0) if is_own => Some(Change::Act(Act::LayFree)),
        did => write(did),
    });
    cell
}

fn spots(chosen: &Chosen, mode: LayoutMode) -> Cell {
    let same = |key: Key| {
        let own = chosen.same(&key.into(), &json!("start"))?;
        own.as_str().map(str::to_owned)
    };
    let along = same(Key::Justify);
    let along = along.and_then(|own| ALONG.iter().position(|(word, ..)| *word == own));
    let across = same(Key::Align);
    let across = across.and_then(|own| ACROSS.iter().position(|(word, ..)| *word == own));
    let is_column = mode == LayoutMode::Column;
    let words = match (along, across) {
        (Some(along), Some(across)) => {
            let (_, _, row, column) = ACROSS[across];
            let first = if is_column { column } else { row };
            let (_, _, row, column) = ALONG[along];
            let more = if is_column { column } else { row };
            if more.is_empty() {
                first.to_owned()
            } else {
                format!("{first}, {more}")
            }
        }
        _ => MIXED.to_owned(),
    };
    let spot = along
        .zip(across)
        .filter(|(along, across)| *along < 3 && *across < 3);
    let spot = spot.map(|(along, across)| {
        if is_column {
            (across, along)
        } else {
            (along, across)
        }
    });
    let shows = Shows::Spots(Spots {
        words: words.into(),
        spot,
        rest: [
            Pick {
                label: if is_column { "Down" } else { "Across" },
                now: along,
                options: ALONG_TITLES,
            },
            Pick {
                label: if is_column { "Across" } else { "Down" },
                now: across,
                options: ACROSS_TITLES,
            },
        ],
    });
    let topic = chosen.topic(Key::Align, "Align", "alignment");
    let mut cell = topic.cell(shows, None, move |topic, did| {
        let keys = |justify: Option<usize>, align: Option<usize>| {
            let mut keys = JsonMap::new();
            if let Some(at) = justify {
                keys.insert("justify".into(), json!(ALONG.get(at)?.0));
            }
            if let Some(at) = align {
                keys.insert("align".into(), json!(ACROSS.get(at)?.0));
            }
            topic.keys(|_| Some(keys.clone()))
        };
        match did {
            Did::Spot(x, y) if is_column => keys(Some(*y), Some(*x)),
            Did::Spot(x, y) => keys(Some(*x), Some(*y)),
            Did::ChoseIn(0, at) => keys(Some(*at), None),
            Did::ChoseIn(1, at) => keys(None, Some(*at)),
            _ => None,
        }
    });
    cell.room = Room::Whole;
    cell
}

/// The columns of a grid: how many, or how wide each is.
fn columns(topic: Topic) -> Cell {
    let now = topic.chosen.same(&topic.way, &json!(2));
    let one = |value: &Json| {
        let words = value.as_str().map(str::to_owned);
        words.unwrap_or_else(|| value.to_string())
    };
    let show = |value: &Json| match value {
        Json::Array(all) => all.iter().map(one).collect::<Vec<_>>().join(", "),
        own => one(own),
    };
    let field = topic.field(now.as_ref(), show);
    topic.cell(Shows::Field(field), now.as_ref(), |topic, did| {
        let own = |words: &str| {
            let number = words.parse::<f64>().ok();
            number.map_or_else(|| json!(words), plain)
        };
        match did {
            Did::Typed(words) if words.trim().is_empty() => topic.put_all(&Json::Null),
            Did::Typed(words) => {
                let all: Vec<Json> = words
                    .split([',', ' '])
                    .filter(|part| !part.is_empty())
                    .map(own)
                    .collect();
                // The key itself knows what it takes.
                let value = match &all[..] {
                    [one] if one.is_number() => one.clone(),
                    _ => Json::Array(all),
                };
                Key::Columns.read(&value).ok()?;
                topic.put_all(&value)
            }
            Did::By(by) => topic.put(|one| {
                let now = topic.chosen.at(one, &topic.way);
                let now = now.map_or(Some(2.0), |now| now.as_f64())?;
                Some(plain((now + by).clamp(1.0, 200.0).round()))
            }),
            _ => None,
        }
    })
}

pub(super) fn section(chosen: &Chosen) -> Option<Section> {
    let chosen = chosen.only(|one| one.fits(Key::Layout))?;
    let mut cells = vec![mode(&chosen)];
    if let Some(own) = chosen.agree(One::layout)
        && own != LayoutMode::Free
    {
        let gap = chosen.topic(Key::Gap, "Gap", "gap");
        cells.push(gap.numbers(Shape::Pair, Number::LENGTH, json!(0)));
        if own == LayoutMode::Grid {
            cells.push(columns(chosen.topic(Key::Columns, "Columns", "columns")));
        }
        let padding = chosen.topic(Key::Padding, "Padding", "padding");
        let mut padding = padding.numbers(Shape::Sides, Number::LENGTH, json!(0));
        padding.room = Room::Whole;
        cells.push(padding);
        cells.push(spots(&chosen, own));
        if own == LayoutMode::Row {
            let wrap = chosen.topic(Key::Wrap, "Go on in a new row when it is full", "wrapping");
            cells.push(wrap.switch(false));
        }
    }
    let clip = chosen.topic(Key::Clip, "Cut off what sticks out", "cutting off");
    cells.push(clip.switch(false));
    Some(Section {
        id: "layout",
        title: Arc::from("Layout"),
        adds: Vec::new(),
        cells,
    })
}

#[cfg(test)]
#[path = "layout_tests.rs"]
mod tests;
