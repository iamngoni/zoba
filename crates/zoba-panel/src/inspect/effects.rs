//
//  Zoba
//  effects.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Shadows, blurs, glass and shaders over a whole layer: `Effects`.

use serde_json::{Value as Json, json};
use zoba_file::{Asset, Color, Key};

use super::{
    Add, Cell, Did, Room, Section, Shows,
    cells::Number,
    chosen::{Chosen, One},
    coats::stem,
    given,
    way::Way,
};

fn all(chosen: &Chosen, one: &One) -> Vec<Json> {
    match chosen.value(one, Key::Effects) {
        Json::Array(all) => all,
        _ => Vec::new(),
    }
}

/// What an effect is, and what sets it apart from others like it.
fn kind(effect: &Json) -> (String, String) {
    let word = |key: &str| effect[key].as_str().unwrap_or_default().to_owned();
    (word("effect"), word("asset"))
}

/// The line over what can be changed about an effect.
fn head(chosen: &Chosen, way: &Way, title: &str) -> Cell {
    let hidden = way.named("hidden");
    let is_hidden = chosen.agree(|one| {
        let own = chosen.at(one, &hidden)?;
        chosen.plain(one, &hidden, &own)?.as_bool()
    });
    let shows = Shows::Head {
        is_hidden: is_hidden.map(Option::unwrap_or_default),
    };
    let topic = chosen.topic(way, title, title.to_lowercase());
    let mut cell = topic.cell(shows, None, move |topic, did| match did {
        Did::Switched(true) => topic
            .chosen
            .put(&title_of(topic), &hidden, |_| Some(Json::Null)),
        Did::Switched(false) => topic
            .chosen
            .put(&title_of(topic), &hidden, |_| Some(json!(true))),
        Did::Removed => topic.put_all(&Json::Null),
        _ => None,
    });
    cell.room = Room::Whole;
    cell.can_go = true;
    cell
}

fn title_of(topic: &super::cells::Topic) -> String {
    format!("the {}", topic.about)
}

/// Everything about one effect.
fn effect(chosen: &Chosen, at: usize, effect: &Json) -> Vec<Cell> {
    let way = Way::from(Key::Effects).item(at);
    let number = |key: &'static str, label: &'static str, about: &'static str, number: Number| {
        chosen.topic(way.named(key), label, about).number(number)
    };
    let length = Number::LENGTH;
    let any = Number::default();
    let color = |key: &'static str, label: &'static str, usual: Color| {
        chosen.topic(way.named(key), label, "colour").color(usual)
    };
    let (word, asset) = kind(effect);
    let (title, cells) = match word.as_str() {
        "shadow" => {
            let is_inner = effect["inner"].as_bool().unwrap_or_default();
            let title = if is_inner { "Inner shadow" } else { "Shadow" };
            let inner = chosen.topic(way.named("inner"), "Inside the layer", "side of the shadow");
            let cells = vec![
                number("x", "X", "shadow's place across", any),
                number("y", "Y", "shadow's place down", any),
                number("blur", "Blur", "shadow's blur", length),
                number("spread", "Spread", "shadow's spread", any),
                color("color", "", Color::BLACK.with_alpha(64)),
                inner.switch(false),
            ];
            (title.to_owned(), cells)
        }
        "blur" => {
            let cells = vec![number("radius", "Blur", "blur", length)];
            ("Blur".to_owned(), cells)
        }
        "backdrop-blur" => {
            let cells = vec![number("radius", "Blur", "blur behind it", length)];
            ("Blur behind it".to_owned(), cells)
        }
        "glass" => {
            let cells = vec![
                number("refraction", "Bend", "bend of the glass", any),
                number("depth", "Rim", "rim of the glass", length),
                number("blur", "Frost", "frost of the glass", length),
                color("tint", "Tint", Color::CLEAR),
            ];
            ("Glass".to_owned(), cells)
        }
        _ => {
            let inputs = way.named("inputs");
            let cells = given::cells(chosen, &asset, &inputs, true);
            (super::capital(stem(&asset)), cells)
        }
    };
    let mut own = vec![head(chosen, &way, &title)];
    own.extend(cells);
    own
}

/// An effect that can be added, as the file has it.
fn new(chosen: &Chosen, title: &str, effect: Json) -> Add {
    let chosen = chosen.clone();
    Add::new(title, move || {
        chosen.put("the effects", &Key::Effects.into(), |one| {
            let mut all = all(&chosen, one);
            all.push(effect.clone());
            Some(Json::Array(all))
        })
    })
}

/// Whether a file is a shader.
fn is_shader(asset: &Asset) -> bool {
    asset.mime.contains("glsl") || asset.mime.contains("sksl") || asset.mime.contains("shader")
}

pub(super) fn section(chosen: &Chosen) -> Option<Section> {
    let chosen = chosen.only(|one| one.fits(Key::Effects))?;
    let kinds = |one: &One| all(&chosen, one).iter().map(kind).collect::<Vec<_>>();
    let is_same = chosen.agree(kinds).is_some();
    let cells = if is_same {
        let first = all(&chosen, chosen.first());
        let own = first.iter().enumerate();
        own.flat_map(|(at, own)| effect(&chosen, at, own)).collect()
    } else {
        let topic = chosen.topic(Key::Effects, "They have different effects", "effects");
        vec![topic.note()]
    };
    let mut adds = vec![
        new(
            &chosen,
            "Shadow",
            json!({"effect": "shadow", "y": 4, "blur": 16, "color": "#0000001F"}),
        ),
        new(
            &chosen,
            "Inner shadow",
            json!({"effect": "shadow", "y": 1, "blur": 2, "color": "#00000033", "inner": true}),
        ),
        new(&chosen, "Blur", json!({"effect": "blur", "radius": 8})),
        new(
            &chosen,
            "Blur behind it",
            json!({"effect": "backdrop-blur", "radius": 16}),
        ),
        new(
            &chosen,
            "Glass",
            json!({"effect": "glass", "refraction": 24, "depth": 16, "blur": 2, "tint": "#FFFFFF1F"}),
        ),
    ];
    let shaders = chosen.doc().assets().filter(|asset| is_shader(asset));
    adds.extend(shaders.map(|asset| {
        let id = asset.id.as_str();
        let title = super::capital(stem(id));
        new(&chosen, &title, json!({"effect": "shader", "asset": id}))
    }));
    Some(Section {
        id: "effects",
        title: "Effects".into(),
        adds,
        cells,
    })
}

#[cfg(test)]
#[path = "effects_tests.rs"]
mod tests;
