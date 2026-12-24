//
//  Zoba
//  testing.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What tests here share.

use std::sync::{Arc, LazyLock};

use serde_json::{Value as Json, json};
use zoba_doc::{
    At, Document, Draft,
    testing::{PAGE, design, design_with, map, path},
};
use zoba_draw::{Look, Stock};
use zoba_file::{Asset, Id, Path};
use zoba_view::{Studio, View, Views};

use crate::{
    Kind, Order, To,
    page::{Pages, Picture, pages},
};

/// One studio for all tests, because each has a thread for every core.
pub(crate) static STUDIO: LazyLock<Studio> =
    LazyLock::new(|| Studio::with(Stock::default()).unwrap());

/// A design, looked at.
pub(crate) fn look_at(doc: &Document) -> Arc<View> {
    Views::new(&STUDIO).of(doc)
}

/// A design with these layers on its page, looked at.
pub(crate) fn view(layers: &[Json]) -> Arc<View> {
    look_at(&design(layers))
}

/// A design with axes such as `{"mode": ["light", "dark"]}`, variables, and
/// layers that may follow them.
pub(crate) fn themed(axes: &Json, vars: &Json, layers: &[Json]) -> Document {
    let mut draft = Draft::new(&design(&[]));
    draft.set_axes(&map(axes)).unwrap();
    draft.set_vars(&map(vars)).unwrap();
    for layer in layers {
        draft.insert_json(&path(PAGE), At::End, layer).unwrap();
    }
    assert_eq!(draft.warnings(), &[] as &[String]);
    draft.finish().0
}

/// A web page, to look into.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Site {
    pub text: String,
    pub pictures: Vec<Picture>,
    pub notes: Vec<String>,
}

impl Site {
    /// The first of these layers, with a style sheet.
    pub fn of(layers: &[Json]) -> Self {
        Self::with(&[], layers)
    }

    /// The same, for layers that need pictures or scripts.
    pub fn with(assets: &[Asset], layers: &[Json]) -> Self {
        Self::new(&look_at(&design_with(assets, layers)), Kind::Html)
    }

    /// The first of these layers, with Tailwind's classes.
    pub fn tailwind(layers: &[Json]) -> Self {
        Self::new(&view(layers), Kind::Tailwind)
    }

    /// The first layer of a design.
    pub fn new(view: &View, kind: Kind) -> Self {
        Self::nth(view, kind, 0)
    }

    /// One of the layers of a design.
    pub fn nth(view: &View, kind: Kind, at: usize) -> Self {
        let layer = view.doc().children(&path(PAGE))[at];
        Self::for_layer(view, layer, kind).unwrap()
    }

    /// Any layer. `None` when nobody can see it.
    pub fn for_layer(view: &View, layer: Id, kind: Kind) -> Option<Self> {
        let pages = pages(view, &[layer.into()], kind, &Look::default());
        let Pages {
            mut all,
            pictures,
            notes,
        } = pages.ok()?;
        Some(Self {
            text: all.remove(0),
            pictures,
            notes,
        })
    }

    /// What the style sheet says about something, on one line.
    pub fn rule(&self, selector: &str) -> String {
        let start = format!("{selector} {{");
        let mut lines = self.text.lines().map(str::trim);
        if lines.find(|line| *line == start).is_none() {
            return String::new();
        }
        let own: Vec<&str> = lines.take_while(|line| *line != "}").collect();
        own.join(" ").trim_end_matches(';').to_owned()
    }

    /// The line of the page that has these words in it.
    pub fn line(&self, words: &str) -> &str {
        let body = self.text.split_once("<body").map_or("", |(_, body)| body);
        let mut lines = body.lines().map(str::trim);
        lines
            .find(|line| line.contains(words))
            .unwrap_or_else(|| panic!("no {words:?} in:\n{}", self.text))
    }
}

/// A frame "Home" of 200 by 100, with some keys of its own and layers in it.
pub(crate) fn home(keys: &Json, layers: &[Json]) -> Json {
    let mut frame = json!({"type": "frame", "name": "Home", "w": 200, "h": 100});
    put(&mut frame, keys);
    frame["children"] = json!(layers);
    frame
}

/// What the style sheet says about a layer in a frame like that.
pub(crate) fn it(frame: &Json, layer: &Json) -> String {
    let mut own = json!({"type": "rect", "name": "It", "w": 80, "h": 40});
    put(&mut own, layer);
    Site::of(&[home(frame, &[own])]).rule(".it")
}

fn put(layer: &mut Json, keys: &Json) {
    for (key, value) in map(keys) {
        layer[key] = value;
    }
}

/// A picture of 40 by 20 that is red all over.
pub(crate) fn red() -> Asset {
    let rect = json!({"id": "red00001", "type": "rect", "w": 40, "h": 20, "fill": "#FF0000"});
    let order = Order {
        scales: vec![1.0],
        ..Order::new(Kind::Png, To::File("red.png".into()))
    };
    let made = order.make(&view(&[rect]), &paths(&["red00001"]), &Look::default());
    Asset::from_picture("Red.png", made.unwrap().files.remove(0).data).unwrap()
}

pub(crate) fn paths(all: &[&str]) -> Vec<Path> {
    all.iter().map(|path| path.parse().unwrap()).collect()
}

/// A phone screen with a heading and a card with two bills in it.
pub(crate) fn screen() -> Json {
    json!({
        "id": "screen01", "type": "frame", "name": "Home", "x": 0, "y": 0, "w": 300, "h": 400,
        "fill": "#FFFFFF", "clip": true, "layout": "column", "gap": 12, "padding": 20, "children": [
            {"id": "heading1", "type": "text", "name": "Heading", "text": "Bills", "size": 24},
            {"id": "card0001", "type": "frame", "name": "Card", "w": "fill", "fill": "#EEF2F0",
             "radius": 12, "layout": "column", "gap": 8, "padding": 16, "children": [
                {"id": "rent0001", "type": "text", "name": "Rent", "text": "Rent"},
                {"id": "fuel0001", "type": "text", "name": "Fuel", "text": "Fuel"},
            ]},
        ],
    })
}
