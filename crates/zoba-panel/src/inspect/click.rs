//
//  Zoba
//  click.rs
//
//  Created by Ngonidzashe Mangudya on 02/01/2027.
//  Copyright (c) 2027 Codecraft Solutions.
//

//! What a click on a layer does while its page is played: which screen it
//! leads to and how that comes, or which variant it shows.

use std::{rc::Rc, sync::Arc};

use serde_json::{Value as Json, json};
use zoba_doc::Document;
use zoba_file::{Id, Key, Value};
use zoba_hand::name_of;

use super::{
    Cell, Did, Offer, Room, Section, Shows, capital,
    cells::{fitting, options},
    chosen::{Chosen, One},
    reuse,
    way::Way,
};

/// Ways for a screen to come.
const MOVES: &[(&str, &str)] = &[
    ("none", "At once"),
    ("fade", "Fades in"),
    ("push", "From the right"),
    ("up", "From below"),
];

/// Where it can be.
const PLACES: &[(&str, &str)] = &[("screen", "Instead of this one"), ("over", "Over this one")];

/// Something a click can do.
struct Aim {
    offer: Offer,
    go: Json,
}

fn aim(title: impl Into<Arc<str>>, note: impl Into<Arc<str>>, go: Json) -> Aim {
    Aim {
        offer: Offer {
            title: title.into(),
            note: note.into(),
            words: go
                .as_str()
                .map_or_else(|| go.to_string(), str::to_owned)
                .into(),
            swatch: None,
        },
        go,
    }
}

/// The ways in which the use differs that changes when a layer says so: its
/// own, or those of what is around it.
fn axes(doc: &Document, one: &One) -> Vec<(Arc<str>, Vec<Arc<str>>)> {
    let set = reuse::set_around(doc, &one.path);
    let Some(Value::VariantAxes(axes)) = set.as_ref().and_then(|set| set.get(Key::Variants)) else {
        return Vec::new();
    };
    let own = axes.0.iter();
    own.map(|(axis, values)| (Arc::clone(axis), values.clone()))
        .collect()
}

/// Everything a click on the layers can do.
fn aims(chosen: &Chosen) -> Vec<Aim> {
    let (doc, view) = (chosen.doc(), chosen.view());
    let own = |one: &One| doc.top_of(one.path.first());
    let mut all = vec![
        aim("Go back", "", json!("back")),
        aim("Next screen", "", json!("next")),
    ];
    if let Some(axes) = chosen.agree(|one| axes(doc, one)) {
        for (axis, values) in axes {
            all.extend(values.iter().map(|value| {
                let go = json!({"show": {&*axis: **value}});
                aim(format!("Show {value}"), capital(&axis), go)
            }));
        }
    }
    let here = own(chosen.first()).and_then(|top| doc.page_of(top));
    for page in doc.pages() {
        let note = if here == Some(page.id) {
            ""
        } else {
            &page.name
        };
        for id in doc.children(&page.id.into()) {
            let layer = doc.layer(*id);
            // Nothing leads to where it is already.
            let is_own = chosen.ones.iter().any(|one| own(one) == Some(*id));
            if let Some(layer) = layer.filter(|_| !is_own && view.is_for_showing(*id)) {
                all.push(aim(name_of(doc, layer), note, json!(id.as_str())));
            }
        }
    }
    all
}

/// The screen or the words that a link leads to.
fn target(go: &Json) -> Option<&str> {
    go.as_str().or_else(|| go["to"].as_str())
}

/// Where it leads, as somebody would say it.
fn spoken(chosen: &Chosen, go: &Json) -> String {
    if let Some(show) = go["show"].as_object() {
        let words: Vec<&str> = show.values().filter_map(Json::as_str).collect();
        return format!("Show {}", words.join(", "));
    }
    match target(go) {
        None => String::new(),
        Some("back") => "Go back".to_owned(),
        Some("next") => "Next screen".to_owned(),
        Some(id) => {
            let doc = chosen.doc();
            let layer = id.parse::<Id>().ok().and_then(|id| doc.layer(id));
            layer.map_or_else(
                || "A screen that is gone".to_owned(),
                |own| name_of(doc, own),
            )
        }
    }
}

/// The same link with something else said about it.
fn with(go: &Json, key: &str, value: &str, usual: &str) -> Json {
    let mut map = match go {
        Json::Object(map) => map.clone(),
        own => [("to".to_owned(), own.clone())].into_iter().collect(),
    };
    map.shift_remove(key);
    if value != usual {
        map.insert(key.to_owned(), json!(value));
    }
    map.into()
}

/// Where it leads.
fn leads(chosen: &Chosen) -> Cell {
    let topic = chosen.topic(Key::Go, "", "where a click leads");
    let now = chosen.same(&topic.way, &Json::Null);
    let field = topic.field(now.as_ref(), |go| spoken(chosen, go));
    let mut cell = topic.cell(Shows::Field(field), None, |topic, did| {
        let Did::Typed(words) = did else { return None };
        let words = words.trim();
        if words.is_empty() {
            return topic.put_all(&Json::Null);
        }
        let all = aims(&topic.chosen);
        let known = all.iter().find(|aim| *aim.offer.words == *words);
        let new = known.map(|aim| aim.go.clone()).or_else(|| {
            let offers = all.iter().map(|aim| aim.offer.clone()).collect();
            let best = fitting(offers, words).into_iter().next()?;
            let found = all.iter().find(|aim| aim.offer.words == best.words)?;
            Some(found.go.clone())
        })?;
        // How a screen comes stays as it was when it is another one.
        topic.put(|one| {
            let was = topic.chosen.at(one, &topic.way).unwrap_or_default();
            let (Some(_), Some(to)) = (target(&was), new.as_str()) else {
                return Some(new.clone());
            };
            let mut go = was.as_object().cloned().unwrap_or_default();
            if matches!(to, "back" | "next") {
                go.shift_remove("as");
            }
            if to == "back" || go.is_empty() {
                return Some(new.clone());
            }
            go.insert("to".to_owned(), new.clone());
            Some(go.into())
        })
    });
    let chosen = chosen.clone();
    cell.offers = Some(Rc::new(move |words| {
        let all = aims(&chosen).into_iter().map(|aim| aim.offer);
        fitting(all.collect(), words)
    }));
    cell.room = Room::Whole;
    cell
}

/// One of the things there are to say about how a screen comes.
fn about(
    chosen: &Chosen,
    key: &'static str,
    label: &'static str,
    words: &'static [(&str, &str)],
) -> Cell {
    let usual = words[0].0;
    let topic = chosen.topic(Key::Go, label, "how the screen comes");
    let said = |one: &One| {
        let go = topic.chosen.at(one, &Way::from(Key::Go));
        let own = go.as_ref().and_then(|go| go[key].as_str());
        own.unwrap_or(usual).to_owned()
    };
    let now = chosen.agree(said);
    let shows = Shows::Pick {
        now: now.and_then(|now| words.iter().position(|(word, _)| *word == now)),
        options: options(words)
            .iter()
            .map(|(_, title)| Arc::clone(title))
            .collect(),
    };
    let mut cell = topic.cell(shows, None, move |topic, did| {
        let Did::Chose(at) = did else { return None };
        let (word, _) = words.get(*at)?;
        topic.put(|one| {
            let go = topic.chosen.at(one, &topic.way)?;
            Some(with(&go, key, word, usual))
        })
    });
    cell.id = format!("go.{key}").into();
    cell.room = Room::Whole;
    cell
}

/// Whether all of the layers lie directly in a screen, where they can stay
/// while the rest of it scrolls.
fn can_stay(chosen: &Chosen) -> bool {
    chosen.ones.iter().all(|one| {
        let layer = one.path.as_id().and_then(|id| chosen.doc().layer(id));
        let around = layer.and_then(|layer| layer.parent.as_id());
        around.is_some_and(|around| chosen.doc().is_screen(around))
    })
}

pub(super) fn section(chosen: &Chosen) -> Option<Section> {
    let chosen = chosen.only(|one| one.fits(Key::Go))?;
    let mut cells = vec![leads(&chosen)];
    let go = |one: &One| {
        let go = chosen.at(one, &Way::from(Key::Go)).unwrap_or_default();
        target(&go).map(str::to_owned)
    };
    let all: Option<Vec<String>> = chosen.ones.iter().map(go).collect();
    if let Some(all) = all.filter(|all| all.iter().all(|to| to != "back")) {
        if all.iter().all(|to| to != "next") {
            cells.push(about(&chosen, "as", "Shown", PLACES));
        }
        cells.push(about(&chosen, "move", "Comes", MOVES));
    }
    let stay = chosen.topic(Key::Stay, "Stays while the screen scrolls", "staying");
    if stay.is_said() || can_stay(&chosen) {
        let mut stay = stay.switch(false);
        stay.room = Room::Whole;
        cells.push(stay);
    }
    Some(Section::new("click", "When clicked", cells))
}

#[cfg(test)]
#[path = "click_tests.rs"]
mod tests;
