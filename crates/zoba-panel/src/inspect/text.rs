//
//  Zoba
//  text.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Words and letters: `Text`.

use std::{rc::Rc, sync::Arc};

use serde_json::{Value as Json, json};
use zoba_doc::{FONT, FONT_SIZE};
use zoba_file::{Key, Kind, Size, Value};
use zoba_hand::Act;

use super::{
    Add, Button, Cell, Change, Did, Offer, Room, Section, Shows,
    cells::{Number, literal, options, plain},
    chosen::{Chosen, One},
};
use crate::number;

/// The most font families a field offers at a time.
const MOST: usize = 80;

/// The weights and what they are called.
const WEIGHTS: [(u16, &str); 9] = [
    (100, "Thin"),
    (200, "Extra light"),
    (300, "Light"),
    (400, "Regular"),
    (500, "Medium"),
    (600, "Semibold"),
    (700, "Bold"),
    (800, "Extra bold"),
    (900, "Black"),
];

const ALIGN: &[(&str, &str, &str)] = &[
    ("left", "text-align-start", "To the left"),
    ("center", "text-align-center", "In the middle"),
    ("right", "text-align-end", "To the right"),
    ("justify", "text-align-justify", "From side to side"),
];

const DOWN: &[(&str, &str, &str)] = &[
    ("top", "align-vertical-justify-start", "At the top"),
    ("middle", "align-vertical-justify-center", "In the middle"),
    ("bottom", "align-vertical-justify-end", "At the bottom"),
];

const CASES: &[(&str, &str)] = &[
    ("", "As it is typed"),
    ("upper", "ALL CAPITALS"),
    ("lower", "all small letters"),
    ("title", "Every Word With A Capital"),
];

/// Features of fonts that people ask for, and what they do.
const FEATURES: &[(&str, &str)] = &[
    ("tnum", "Figures all as wide"),
    ("lnum", "Figures as tall as capitals"),
    ("onum", "Figures like small letters"),
    ("zero", "Zero with a stroke"),
    ("frac", "Fractions"),
    ("ordn", "Raised endings of numbers"),
    ("sups", "Raised"),
    ("subs", "Lowered"),
    ("smcp", "Small capitals"),
    ("c2sc", "Capitals as small capitals"),
    ("case", "Signs that suit capitals"),
    ("dlig", "More joined letters"),
    ("swsh", "Swashes"),
    ("calt", "Letters that suit their neighbours"),
    ("ss01", "Other letters, set 1"),
    ("ss02", "Other letters, set 2"),
    ("ss03", "Other letters, set 3"),
    ("ss04", "Other letters, set 4"),
    ("cv11", "Other letter, number 11"),
];

fn offer(title: &str, note: &str, words: &str) -> Offer {
    Offer {
        title: title.into(),
        note: note.into(),
        words: words.into(),
        swatch: None,
    }
}

/// The words themselves. Those with several styles are changed on the canvas,
/// where one can see which is which.
fn words(chosen: &Chosen) -> Cell {
    let mut cell = chosen.topic(Key::Text, "", "words").words("");
    let is_mixed = |one: &One| one.layer.get(Key::Runs).is_some();
    let joined = |one: &One| match one.layer.get(Key::Runs) {
        Some(Value::Runs(runs)) => runs.iter().map(|run| &*run.text).collect(),
        _ => String::new(),
    };
    if let Shows::Field(mut field) = cell.shows.clone() {
        if chosen.ones.iter().any(is_mixed) {
            field.is_off = true;
            if let Some(one) = chosen.single() {
                field.text = joined(one).into();
            }
        }
        cell.shows = Shows::Words(field);
    }
    cell
}

/// The font family, with those there are.
fn font(chosen: &Chosen) -> Cell {
    let mut cell = chosen.topic(Key::Font, "", "font").words(FONT);
    let studio = chosen.view().studio().clone();
    if let Shows::Field(field) = &mut cell.shows
        && !field.is_mixed
    {
        let name = if cell.follows.is_some() {
            Arc::clone(&field.hint)
        } else {
            Arc::clone(&field.text)
        };
        let fonts = &studio.stock().fonts;
        if fonts.is_coming([&*name]) {
            field.hint = "on its way".into();
        } else if !fonts.has(&name) {
            field.hint = "not found".into();
        }
    }
    let used = {
        // What the design uses already comes first.
        let mut own: Vec<Arc<str>> = Vec::new();
        for layer in chosen.doc().layers() {
            if let Some(Value::Name(name)) = layer.get(Key::Font)
                && let Some(name) = name.literal()
                && !own.contains(name)
            {
                own.push(Arc::clone(name));
            }
        }
        own.sort_by_key(|name| name.to_lowercase());
        own
    };
    cell.offers = Some(Rc::new(move |words| {
        let wanted = words.trim().to_lowercase();
        let own = used.iter();
        let own = own.filter(|name| name.to_lowercase().contains(&wanted));
        let mut all: Vec<Offer> = own
            .map(|name| offer(name, "in this design", name))
            .collect();
        if let Some(library) = studio.library() {
            for family in library.search(words, MOST) {
                if !all.iter().any(|known| *known.title == *family.name) {
                    all.push(offer(&family.name, family.kind.word(), &family.name));
                }
            }
        }
        all
    }));
    cell
}

/// How heavy the letters are, by name.
fn weight(chosen: &Chosen) -> Cell {
    let named = |weight: f64| {
        let known = WEIGHTS.iter();
        let known = known.map(|(own, title)| (f64::from(*own), *title));
        known
            .into_iter()
            .find(|(own, _)| (own - weight).abs() < 0.5)
            .map(|(_, title)| title)
    };
    let weights = Number {
        usual: 400.0,
        least: 1.0,
        most: 1000.0,
        step: 100.0,
        ..Number::default()
    };
    let topic = chosen.topic(Key::Weight, "", "weight");
    let now = chosen.same(&topic.way, &json!(400));
    let mut cell = topic.number(weights);
    if let Shows::Field(field) = &mut cell.shows
        && let Some(own) = now.as_ref().and_then(Json::as_f64)
        && let Some(title) = named(own)
    {
        field.text = title.into();
        field.typed = title.into();
        field.hint = number::show(own).into();
    }
    let write = Rc::clone(&cell.write);
    cell.write = Rc::new(move |did| {
        // Its name is as good as the number.
        let Did::Typed(words) = did else {
            return write(did);
        };
        let small = words.trim().to_lowercase().replace([' ', '-'], "");
        let known = WEIGHTS.iter().find(|(_, title)| {
            let title = title.to_lowercase().replace(' ', "");
            title == small
        });
        match known {
            Some((own, _)) => write(&Did::Typed(own.to_string())),
            None => write(did),
        }
    });
    let family = chosen
        .single()
        .and_then(|one| chosen.at(one, &Key::Font.into()))
        .and_then(|value| value.as_str().map(str::to_owned))
        .unwrap_or_else(|| FONT.to_owned());
    let studio = chosen.view().studio().clone();
    cell.offers = Some(Rc::new(move |_| {
        let known = studio.library().and_then(|library| {
            let found = library.search(&family, 1);
            found.into_iter().find(|own| *own.name == *family)
        });
        let has = |weight: u16| match &known {
            Some(own) if own.varies => {
                own.weights.first().is_none_or(|first| *first <= weight)
                    && own.weights.last().is_none_or(|last| *last >= weight)
            }
            Some(own) => own.weights.contains(&weight),
            None => true,
        };
        let own = WEIGHTS.iter().filter(|(own, _)| has(*own));
        own.map(|(own, title)| offer(title, &own.to_string(), &own.to_string()))
            .collect()
    }));
    cell
}

/// The height of a line. It is kept as a share of the size, but people often
/// have it in points.
fn line_height(chosen: &Chosen) -> Cell {
    /// Nobody makes lines this many times as tall as the letters.
    const POINTS: f64 = 4.0;
    let topic = chosen.topic(Key::LineHeight, "Line", "line height");
    let now = chosen.same(&topic.way, &Json::Null);
    let size = |chosen: &Chosen, one: &One| {
        chosen
            .number(one, &Key::FontSize.into(), f64::from(FONT_SIZE))
            .filter(|size| *size > 0.0)
    };
    let mut cell = topic.number(Number {
        usual: 1.2,
        least: 0.0,
        step: 0.05,
        ..Number::default()
    });
    if let Shows::Field(field) = &mut cell.shows {
        match &now {
            Some(Json::Null) => {
                field.text = "Auto".into();
                field.typed = "".into();
            }
            Some(own) => {
                let one = chosen.first();
                let points = own.as_f64().zip(size(chosen, one));
                if let Some((own, size)) = points {
                    field.hint = number::show(own * size).into();
                }
            }
            None => {}
        }
    }
    let write = Rc::clone(&cell.write);
    let topic = chosen.topic(Key::LineHeight, "Line", "line height");
    cell.write = Rc::new(move |did| {
        let Did::Typed(words) = did else {
            return write(did);
        };
        if words.trim().eq_ignore_ascii_case("auto") {
            return topic.put_all(&Json::Null);
        }
        match number::read(words, None) {
            Some(own) if own >= POINTS => {
                topic.put(|one| Some(plain(own / size(&topic.chosen, one)?)))
            }
            _ => write(did),
        }
    });
    cell
}

/// Slanted, underlined and struck through.
fn style(chosen: &Chosen) -> Cell {
    const STYLES: [(Key, Act, &str); 4] = [
        (Key::Weight, Act::Bold, "bold"),
        (Key::Italic, Act::Italic, "italic"),
        (Key::Underline, Act::Underline, "underline"),
        (Key::Strike, Act::Strike, "strikethrough"),
    ];
    let is_on = |key: Key| {
        let value = chosen.same(&key.into(), &Json::Null);
        value.is_some_and(|value| match value {
            Json::Number(own) => own.as_f64().is_some_and(|own| own >= 600.0),
            own => own.as_bool().unwrap_or_default(),
        })
    };
    let buttons = STYLES.map(|(key, act, icon)| Button {
        icon,
        title: act.title(),
        is_on: is_on(key),
    });
    let topic = chosen.topic(Key::Italic, "", "style of the letters");
    topic.cell(Shows::Buttons(buttons.into()), None, |_, did| match did {
        Did::Chose(at) => Some(Change::Act(STYLES.get(*at)?.1)),
        _ => None,
    })
}

/// The font's own features, by their names of four letters.
fn features(chosen: &Chosen) -> Cell {
    let topic = chosen.topic(Key::Features, "Features", "features of the font");
    let now = chosen.same(&topic.way, &json!([]));
    let show = |value: &Json| {
        let all = value.as_array().into_iter().flatten();
        let all: Vec<&str> = all.filter_map(Json::as_str).collect();
        all.join(", ")
    };
    let field = topic.field(now.as_ref(), show);
    let mut cell = topic.cell(Shows::Field(field), now.as_ref(), |topic, did| {
        let Did::Typed(words) = did else { return None };
        let own = words.split([',', ' ']).filter(|own| !own.is_empty());
        let own: Json = own.map(|own| json!(own)).collect();
        if own.as_array().is_some_and(Vec::is_empty) {
            return topic.put_all(&Json::Null);
        }
        Key::Features.read(&own).ok()?;
        topic.put_all(&own)
    });
    let has = now.as_ref().map_or_default(show);
    cell.offers = Some(Rc::new(move |_| {
        // Taking one adds it to those there are, or takes it out again.
        let own: Vec<&str> = has.split(", ").filter(|own| !own.is_empty()).collect();
        let all = FEATURES.iter().map(|(tag, title)| {
            let words: Vec<&str> = if own.contains(tag) {
                own.iter().copied().filter(|other| other != tag).collect()
            } else {
                own.iter().copied().chain([*tag]).collect()
            };
            let note = if own.contains(tag) { "on" } else { tag };
            offer(title, note, &words.join(", "))
        });
        all.collect()
    }));
    cell.room = Room::Whole;
    cell
}

/// How a font that can change its shape is set, such as `opsz 32`.
fn axes(chosen: &Chosen) -> Cell {
    let topic = chosen.topic(Key::Axes, "Shape", "shape of the letters");
    let now = chosen.same(&topic.way, &json!({}));
    let show = |value: &Json| {
        let all = value.as_object().into_iter().flatten();
        let all: Vec<String> = all.map(|(tag, own)| format!("{tag} {own}")).collect();
        all.join(", ")
    };
    let field = topic.field(now.as_ref(), show);
    let mut cell = topic.cell(Shows::Field(field), now.as_ref(), |topic, did| {
        let Did::Typed(words) = did else { return None };
        if words.trim().is_empty() {
            return topic.put_all(&Json::Null);
        }
        let own = words.split(',').map(|one| {
            let (tag, value) = one.trim().split_once([' ', ':', '='])?;
            Some((tag.to_owned(), plain(number::read(value, None)?)))
        });
        let own = Json::Object(own.collect::<Option<_>>()?);
        Key::Axes.read(&own).ok()?;
        topic.put_all(&own)
    });
    cell.room = Room::Whole;
    cell
}

/// Something about texts that most don't have. It is only shown once it is
/// there, and added from the menu until then.
struct Extra {
    key: Key,
    title: &'static str,
    /// What it starts as.
    first: Json,
    cell: fn(&Chosen) -> Cell,
}

fn extras() -> [Extra; 6] {
    [
        Extra {
            key: Key::Case,
            title: "Other letter case",
            first: json!("upper"),
            cell: |chosen| {
                let topic = chosen.topic(Key::Case, "", "letter case");
                let mut cell = topic.pick("", options(CASES));
                let write = Rc::clone(&cell.write);
                let topic = chosen.topic(Key::Case, "", "letter case");
                cell.write = Rc::new(move |did| match did {
                    Did::Chose(0) => topic.put_all(&Json::Null),
                    did => write(did),
                });
                cell.room = Room::Whole;
                cell
            },
        },
        Extra {
            key: Key::Lines,
            title: "Most lines",
            first: json!(2),
            cell: |chosen| {
                let topic = chosen.topic(Key::Lines, "Most lines", "number of lines");
                let mut cell = topic.number(Number::COUNT);
                cell.room = Room::Whole;
                cell
            },
        },
        Extra {
            key: Key::Raise,
            title: "Raised letters",
            first: json!(4),
            cell: |chosen| {
                let topic = chosen.topic(Key::Raise, "Raised by", "height above the line");
                let mut cell = topic.number(Number::default());
                cell.room = Room::Whole;
                cell
            },
        },
        Extra {
            key: Key::Link,
            title: "Link",
            first: json!("https://"),
            cell: |chosen| {
                let topic = chosen.topic(Key::Link, "Link", "link");
                let now = chosen.same(&topic.way, &json!(""));
                let field = topic.field(now.as_ref(), literal);
                let mut cell = topic.cell(Shows::Field(field), now.as_ref(), |topic, did| {
                    let Did::Typed(words) = did else { return None };
                    let words = words.trim();
                    let own = if words.is_empty() {
                        Json::Null
                    } else {
                        json!(words)
                    };
                    topic.put_all(&own)
                });
                cell.room = Room::Whole;
                cell
            },
        },
        Extra {
            key: Key::Features,
            title: "Features of the font",
            first: json!(["tnum"]),
            cell: features,
        },
        Extra {
            key: Key::Axes,
            title: "Shape of the letters",
            first: json!({"opsz": 16}),
            cell: axes,
        },
    ]
}

pub(super) fn section(chosen: &Chosen) -> Option<Section> {
    let chosen = chosen.only(|one| one.kind == Kind::Text)?;
    let mut cells = vec![words(&chosen), font(&chosen), weight(&chosen)];
    let size = Number::LENGTH.usually(f64::from(FONT_SIZE));
    cells.push(
        chosen
            .topic(Key::FontSize, "Size", "text size")
            .number(size),
    );
    cells.push(line_height(&chosen));
    let letters = Number {
        step: 0.1,
        ..Number::default()
    };
    let topic = chosen.topic(Key::Tracking, "Letters", "space between letters");
    cells.push(topic.number(letters));
    cells.push(style(&chosen));
    cells.push(
        chosen
            .topic(Key::TextAlign, "", "text alignment")
            .buttons("left", ALIGN),
    );
    // Only a text that is taller than its lines has room to move them.
    let is_tall = |one: &One| {
        one.layer.get(Key::VAlign).is_some()
            || matches!(one.size(Key::H), Some(Size::Fill | Size::Is(_)))
    };
    if chosen.ones.iter().any(is_tall) {
        let topic = chosen.topic(Key::VAlign, "", "place of the lines");
        cells.push(topic.buttons("top", DOWN));
    }
    let mut adds = Vec::new();
    for extra in extras() {
        let topic = chosen.topic(extra.key, "", extra.title.to_lowercase());
        if topic.is_said() {
            cells.push((extra.cell)(&chosen));
        } else {
            adds.push(Add::new(extra.title, move || topic.put_all(&extra.first)));
        }
    }
    Some(Section::new("text", "Text", cells).adding(adds))
}

#[cfg(test)]
#[path = "text_tests.rs"]
mod tests;
