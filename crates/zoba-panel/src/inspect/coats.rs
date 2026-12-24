//
//  Zoba
//  coats.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What layers are painted with: `Fill` and `Border`.

use std::sync::Arc;

use serde_json::{Value as Json, json};
use zoba_doc::Resolver;
use zoba_file::{AssetId, Color, Key, Kind, Value};

use super::{
    Add, Cell, Change, Coat, Did, Field, Room, Section, Shows, Swatch,
    cells::{MIXED, Number, Topic, options, plain, read_color},
    chosen::{Chosen, One},
    several::Shape,
    way::Way,
};
use crate::number;

/// What the kinds of paint are called.
const KINDS: [(&str, &str); 6] = [
    ("linear", "Gradient"),
    ("radial", "Ring gradient"),
    ("angular", "Round gradient"),
    ("mesh", "Mesh"),
    ("image", "Picture"),
    ("shader", "Shader"),
];

/// The colour of a new coat, and of one over others.
const FIRST: &str = "#D9DCE0";
const OVER: &str = "#00000033";

/// The kind of paint something is.
pub(super) fn kind(paint: &Json) -> &str {
    paint["paint"].as_str().unwrap_or("solid")
}

/// What a kind of paint is called.
fn title(kind: &str) -> &'static str {
    let own = KINDS.iter().find(|(word, _)| *word == kind);
    own.map_or("Colour", |(_, title)| title)
}

/// The name of an asset, without what keeps it apart from others.
pub(super) fn stem(asset: &str) -> &str {
    asset.rsplit_once('-').map_or(asset, |(stem, _)| stem)
}

/// The colour of a plain coat that follows no variable.
fn own_color(paint: &Json) -> Option<Color> {
    paint.get("color")?.as_str()?.parse().ok()
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "kept between nothing and all of it first"
)]
fn to_alpha(share: f64) -> u8 {
    (share.clamp(0.0, 1.0) * 255.0).round() as u8
}

/// The same paint, so solid. A plain colour says it in its last two digits.
fn with_share(mut paint: Json, share: f64) -> Json {
    let share = share.clamp(0.0, 1.0);
    let color = own_color(&paint);
    let Some(map) = paint.as_object_mut() else {
        return paint;
    };
    map.shift_remove("opacity");
    if let Some(color) = color {
        let color = color.with_alpha(to_alpha(share));
        map.insert("color".into(), json!(color.to_string()));
    } else if share < 1.0 {
        map.insert("opacity".into(), plain(share));
    }
    paint
}

/// What a paint of a layer looks like by itself.
pub(super) fn painted(chosen: &Chosen, one: &One, paint: &Json) -> Swatch {
    let Ok(Value::Paints(paints)) = Key::Fill.read(paint) else {
        return Swatch::default();
    };
    let Some(paint) = paints.0.first() else {
        return Swatch::default();
    };
    // A library keeps its pictures to itself.
    let doc = chosen.doc();
    let home = paint_asset(&paint.kind).and_then(|id| home_of(doc, id));
    let mut resolver = Resolver::new(home.unwrap_or(doc));
    let fill = resolver.paint(paint, &chosen.theme(one));
    Swatch(fill.into_iter().collect())
}

const fn paint_asset(kind: &zoba_file::PaintKind) -> Option<&AssetId> {
    match kind {
        zoba_file::PaintKind::Image { asset, .. } | zoba_file::PaintKind::Shader { asset, .. } => {
            Some(asset)
        }
        _ => None,
    }
}

/// The library that has an asset, when the design doesn't.
fn home_of<'a>(doc: &'a zoba_doc::Document, id: &AssetId) -> Option<&'a zoba_doc::Document> {
    if doc.asset(id).is_some() {
        return None;
    }
    let own = doc.linked().values().map(|own| &**own);
    own.into_iter().find(|own| own.asset_anywhere(id).is_some())
}

/// A list of paints: the fills, or what one border is painted with.
#[derive(Clone)]
struct Coats {
    chosen: Chosen,
    /// The way to the list.
    way: Way,
    /// Which border it is for.
    border: Option<usize>,
    about: &'static str,
}

impl Coats {
    fn all(&self, one: &One) -> Vec<Json> {
        match self.chosen.at(one, &self.way) {
            Some(Json::Array(all)) => all,
            _ => Vec::new(),
        }
    }

    /// The change that puts another paint in the place of one.
    fn change(&self, at: usize, change: impl Fn(&One, Json) -> Option<Json>) -> Option<Change> {
        let item = self.way.item(at);
        let thing = format!("the {}", self.about);
        self.chosen.put(&thing, &item, |one| {
            change(one, self.chosen.at(one, &item)?)
        })
    }

    /// How solid a paint of a layer is, with what its colour says.
    fn share(&self, one: &One, at: usize) -> Option<f64> {
        let item = self.way.item(at);
        let paint = self.chosen.at(one, &item)?;
        let own = self.chosen.number(one, &item.named("opacity"), 1.0)?;
        let color = own_color(&paint).map_or(1.0, |color| f64::from(color.alpha()));
        Some(own * color)
    }

    fn set_share(&self, at: usize, change: impl Fn(f64) -> Option<f64>) -> Option<Change> {
        self.change(at, |one, paint| {
            Some(with_share(paint, change(self.share(one, at)?)?))
        })
    }

    /// Takes one out. The last one of a border takes the border with it.
    fn remove(&self, at: usize) -> Option<Change> {
        let key = self.way.key;
        self.chosen
            .put(&format!("the {}", self.about), &key.into(), |one| {
                let all = self.chosen.value(one, key);
                let left = match self.border {
                    Some(border) if self.all(one).len() == 1 => {
                        Way::from(key).item(border).put(all, Json::Null)
                    }
                    _ => self.way.item(at).put(all, Json::Null),
                };
                // Words without a fill would be black again.
                let is_drawn = matches!(one.kind, Kind::Text | Kind::Icon | Kind::Note);
                let is_empty = left.as_array().is_some_and(Vec::is_empty);
                Some(if is_empty && !(is_drawn && key == Key::Fill) {
                    Json::Null
                } else {
                    left
                })
            })
    }

    fn typed(&self, topic: &Topic, at: usize, words: &str) -> Option<Change> {
        if words.trim().is_empty() {
            return self.remove(at);
        }
        let name = topic.named(words);
        let color = match &name {
            Some(_) => None,
            None => Some(read_color(words)?),
        };
        self.change(at, |one, paint| {
            let mut new = json!({"paint": "solid"});
            for key in ["opacity", "blend", "hidden"] {
                if let Some(value) = paint.get(key) {
                    new[key] = value.clone();
                }
            }
            let Some(mut color) = color else {
                new["color"] = json!(format!("${}", name.as_deref()?));
                // It stays as solid as it was.
                let share = self.share(one, at)?;
                return Some(with_share(new, share));
            };
            // A colour that doesn't say so itself stays as solid as it was.
            if color.a == 255
                && let Some(old) = own_color(&paint)
            {
                color = color.with_alpha(old.a);
            }
            new["color"] = json!(color.to_string());
            Some(new)
        })
    }

    fn step(&self, at: usize, by: isize) -> Option<Change> {
        let to = at.checked_add_signed(by)?;
        self.chosen
            .put(&format!("the {}", self.about), &self.way, |one| {
                let mut all = self.all(one);
                if at.max(to) >= all.len() {
                    return None;
                }
                all.swap(at, to);
                Some(Json::Array(all))
            })
    }

    /// One coat, on one line.
    fn cell(&self, at: usize, count: usize) -> Cell {
        let chosen = &self.chosen;
        let one = chosen.first();
        let item = self.way.item(at);
        let first = chosen.at(one, &item).unwrap_or_default();
        let is_plain = kind(&first) == "solid";
        let mut topic = chosen.topic(&item, "", self.about);
        if is_plain {
            topic.way = item.named("color");
        }
        topic.kind = Some("color");
        topic.is_whole = count == 1 && self.border.is_none();
        let now = chosen.same(&topic.way, &Json::Null);
        let paint = chosen.same(&item, &Json::Null);
        // The same colour is the same, however solid each of them is.
        let color = chosen.agree(|one| {
            let own = own_color(&chosen.at(one, &item)?)?;
            Some(own.with_alpha(255))
        });
        let differs = |one: &One| chosen.differs_inside(one, self.way.key);
        let differs = chosen.ones.iter().any(differs);
        let color = color.flatten().filter(|_| is_plain && !differs);
        let now = now.or_else(|| Some(json!(color?.to_string())));
        let paint = paint.or_else(|| Some(json!({"paint": "solid", "color": color?.to_string()})));
        let name = |value: &Json| {
            let color: Option<Color> = value.as_str().and_then(|own| own.parse().ok());
            color.map_or_else(
                || title(kind(&first)).to_owned(),
                |color| color.with_alpha(255).to_string(),
            )
        };
        let mut field = topic.field(now.as_ref(), name);
        if !is_plain && let Some(asset) = first["asset"].as_str() {
            field.hint = stem(asset).into();
        }
        let shown = paint.as_ref().map(|paint| painted(chosen, one, paint));
        field.swatch = Some(shown.unwrap_or_default());
        let words = |share: Option<f64>| share.map(|own| format!("{}%", (own * 100.0).round()));
        let share = match chosen.agree(|one| words(self.share(one, at))) {
            Some(share) => {
                let share: Arc<str> = share.unwrap_or_default().into();
                Field {
                    text: Arc::clone(&share),
                    typed: share,
                    step: Some(1.0),
                    ..Field::default()
                }
            }
            None => Field {
                text: MIXED.into(),
                is_mixed: true,
                step: Some(1.0),
                ..Field::default()
            },
        };
        let hidden = item.named("hidden");
        let is_hidden = |one: &One| {
            let own = chosen.at(one, &hidden)?;
            chosen.plain(one, &hidden, &own)?.as_bool()
        };
        let shows = Shows::Coat(Coat {
            field,
            share,
            is_hidden: chosen.ones.iter().all(|one| is_hidden(one) == Some(true)),
            coat: chosen.single().map(|one| zoba_hand::Coat {
                path: one.path.clone(),
                border: self.border,
                at,
            }),
        });
        let coats = self.clone();
        let mut cell = topic.cell(shows, now.as_ref(), move |topic, did| match did {
            Did::Typed(words) => coats.typed(topic, at, words),
            Did::Share(words) => coats.set_share(at, |now| {
                let own = number::read(words, Some(now * 100.0))?;
                Some(own / 100.0)
            }),
            Did::ShareBy(by) => coats.set_share(at, |now| Some(now + by / 100.0)),
            Did::Switched(on) => coats.change(at, |_, mut paint| {
                paint["hidden"] = json!(!on);
                Some(paint)
            }),
            Did::Removed => coats.remove(at),
            Did::Moved(by) => coats.step(at, *by),
            _ => None,
        });
        cell.id = item.id();
        cell.room = Room::Whole;
        cell.can_go = true;
        cell
    }

    /// All of them, the one on top first. `None` when the layers have others.
    fn cells(&self) -> Option<Vec<Cell>> {
        let kinds = |one: &One| {
            let all = self.all(one);
            all.iter()
                .map(|own| kind(own).to_owned())
                .collect::<Vec<_>>()
        };
        let count = self.chosen.agree(kinds)?.len();
        Some((0..count).rev().map(|at| self.cell(at, count)).collect())
    }
}

/// The fills of a part that a component has a name for.
pub(super) fn named(chosen: &Chosen, label: &str) -> Vec<Cell> {
    let coats = Coats {
        chosen: chosen.clone(),
        way: Key::Fill.into(),
        border: None,
        about: "fill",
    };
    let mut cells = coats.cells().unwrap_or_default();
    if let Some(first) = cells.first_mut() {
        first.label = label.into();
    }
    cells
}

/// `Fill`.
pub(super) fn fills(chosen: &Chosen) -> Option<Section> {
    let chosen = chosen.only(|one| one.fits(Key::Fill))?;
    let coats = Coats {
        chosen: chosen.clone(),
        way: Key::Fill.into(),
        border: None,
        about: "fill",
    };
    let cells = coats
        .cells()
        .unwrap_or_else(|| vec![chosen.topic(Key::Fill, "Filled differently", "fill").note()]);
    let add = Add::new("Add a fill", move || {
        coats.chosen.put("the fill", &coats.way, |one| {
            let mut all = coats.all(one);
            let color = if all.is_empty() { FIRST } else { OVER };
            all.push(json!({"paint": "solid", "color": color}));
            Some(Json::Array(all))
        })
    });
    Some(Section {
        id: "fill",
        title: "Fill".into(),
        adds: vec![add],
        cells,
    })
}

const SIDES: &[(&str, &str)] = &[
    ("inside", "Inside"),
    ("center", "In the middle"),
    ("outside", "Outside"),
];

const ENDS: &[(&str, &str)] = &[
    ("butt", "Cut off"),
    ("round", "Round"),
    ("square", "Square"),
];

const CORNERS: &[(&str, &str)] = &[
    ("miter", "Pointed"),
    ("round", "Round"),
    ("bevel", "Cut off"),
];

/// Everything about one border.
fn border(chosen: &Chosen, at: usize) -> Option<Vec<Cell>> {
    let way = Way::from(Key::Stroke).item(at);
    let coats = Coats {
        chosen: chosen.clone(),
        way: way.named("paint"),
        border: Some(at),
        about: "border",
    };
    let mut cells = coats.cells()?;
    let width = chosen.topic(way.named("width"), "Width", "border's width");
    cells.push(width.numbers(Shape::Sides, Number::LENGTH, json!(1)));
    let side = chosen.topic(way.named("align"), "", "border's side");
    cells.push(side.pick("inside", options(SIDES)));
    let dash = chosen.topic(way.named("dash"), "Dashes", "dashes");
    let has_ends = dash.is_said() || chosen.ones.iter().any(|one| one.kind == Kind::Path);
    cells.push(dash.numbers(Shape::List, Number::LENGTH, json!([])));
    let corners = chosen.topic(way.named("join"), "Corners", "border's corners");
    cells.push(corners.pick("miter", options(CORNERS)));
    if has_ends {
        let ends = chosen.topic(way.named("cap"), "Ends", "ends of the line");
        cells.push(ends.pick("butt", options(ENDS)));
    }
    Some(cells)
}

/// `Border`.
pub(super) fn borders(chosen: &Chosen) -> Option<Section> {
    let chosen = chosen.only(|one| one.fits(Key::Stroke))?;
    let way = Way::from(Key::Stroke);
    let all = |chosen: &Chosen, one: &One| match chosen.value(one, Key::Stroke) {
        Json::Array(all) => all,
        _ => Vec::new(),
    };
    let count = chosen.agree(|one| all(&chosen, one).len());
    let cells = count.and_then(|count| {
        let own = (0..count).rev().map(|at| border(&chosen, at));
        own.collect::<Option<Vec<_>>>()
    });
    let cells = cells.map_or_else(
        || {
            let topic = chosen.topic(Key::Stroke, "They have different borders", "border");
            vec![topic.note()]
        },
        |all| all.into_iter().flatten().collect(),
    );
    let add = Add::new("Add a border", move || {
        chosen.put("the border", &way, |one| {
            let mut all = all(&chosen, one);
            let mut new = json!({"paint": "#000000", "width": 1});
            if one.kind == Kind::Path {
                // An open line has no inside.
                new["align"] = json!("center");
            }
            all.push(new);
            Some(Json::Array(all))
        })
    });
    Some(Section {
        id: "border",
        title: "Border".into(),
        adds: vec![add],
        cells,
    })
}

#[cfg(test)]
#[path = "coats_tests.rs"]
mod tests;
