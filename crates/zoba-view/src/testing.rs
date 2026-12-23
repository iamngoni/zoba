//
//  Zoba
//  testing.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What tests here share.

use std::sync::LazyLock;

use serde_json::{Value as Json, json};
use zoba_doc::{
    At, Document, Draft, EditError,
    testing::{PAGE, design, path},
};
use zoba_draw::Stock;
use zoba_file::Id;

use crate::{Studio, View, Views};

/// One studio for all tests, because each has a thread for every core.
static STUDIO: LazyLock<Studio> = LazyLock::new(|| Studio::with(Stock::default()).unwrap());

pub(crate) fn studio() -> Studio {
    STUDIO.clone()
}

/// A design with these layers on its page, looked at.
pub(crate) fn view(layers: &[Json]) -> std::sync::Arc<View> {
    Views::new(&studio()).of(&design(layers))
}

/// The same design, changed.
pub(crate) fn changed(
    doc: &Document,
    change: impl FnOnce(&mut Draft) -> Result<(), EditError>,
) -> Document {
    let mut draft = Draft::new(doc);
    change(&mut draft).unwrap();
    draft.finish().0
}

/// The same design with one more layer on its page.
pub(crate) fn added(doc: &Document, layer: &Json) -> Document {
    changed(doc, |draft| {
        draft.insert_json(&path(PAGE), At::End, layer).map(drop)
    })
}

pub(crate) fn page() -> Id {
    PAGE.parse().unwrap()
}

/// A phone screen with a title and a card on it.
pub(crate) fn screen(id: &str, x: f64) -> Json {
    let name = |part: &str| format!("{part}{}", &id[id.len() - 4..]);
    json!({
        "id": id, "type": "frame", "name": "Home", "x": x, "w": 200, "h": 300,
        "fill": "#FFFFFF", "clip": true, "children": [
            {"id": name("titl"), "type": "text", "x": 10, "y": 20, "text": "Bills", "size": 20},
            {"id": name("card"), "type": "frame", "x": 10, "y": 60, "w": 180, "h": 80,
             "fill": "#17231F", "radius": 8},
        ],
    })
}

/// What looks wrong in these layers, in words.
pub(crate) fn wrong(layers: &[Json]) -> Vec<String> {
    let view = view(layers);
    let tops = view.doc().children(&page().into());
    let found = view.check(tops, &zoba_draw::Look::default());
    found.iter().map(ToString::to_string).collect()
}
