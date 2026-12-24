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
    testing::{PAGE, design, map, path},
};
use zoba_draw::Stock;
use zoba_file::Path;
use zoba_view::{Studio, View, Views};

/// One studio for all tests, because each has a thread for every core.
static STUDIO: LazyLock<Studio> = LazyLock::new(|| Studio::with(Stock::default()).unwrap());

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
