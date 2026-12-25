//
//  Zoba
//  ground_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for what a picture stands on.

use serde_json::{Value as Json, json};
use zoba_doc::testing::{design_with, path};
use zoba_file::Asset;

use super::*;
use crate::{Views, testing::studio};

fn bike() -> Asset {
    Asset::text(
        "bike.svg",
        "image/svg+xml",
        "<svg xmlns='http://www.w3.org/2000/svg'/>",
    )
}

/// What the picture on `aaaaaaa9` stands on in these layers.
fn ground(layers: &[Json]) -> Option<String> {
    let bike = bike();
    let doc = design_with(std::slice::from_ref(&bike), layers);
    let view = Views::new(&studio()).of(&doc);
    let ground = view.ground(&path("aaaaaaa9"), &bike.id);
    ground.map(|color| color.to_string())
}

/// A layer that shows the picture, with more keys.
fn shows(more: Json) -> Json {
    let paint = json!({"paint": "image", "asset": bike().id.as_str()});
    let mut layer = json!({"id": "aaaaaaa9", "type": "rect", "x": 40, "y": 40, "w": 40, "h": 40,
                           "fill": paint});
    for (key, value) in more.as_object().unwrap() {
        layer[key] = if key == "fill" {
            json!([value, layer["fill"]])
        } else {
            value.clone()
        };
    }
    layer
}

fn on(fill: Json, children: Vec<Json>) -> Json {
    json!({"id": "aaaaaaa1", "type": "frame", "w": 200, "h": 200, "fill": fill,
           "children": children})
}

#[test]
fn it_is_the_nearest_colour_behind_it() {
    assert_eq!(ground(&[shows(json!({}))]).unwrap(), CANVAS.to_string());
    let frame = on(json!("#F6EFE3"), vec![shows(json!({}))]);
    assert_eq!(ground(&[frame]).unwrap(), "#F6EFE3");
    // One without a fill lets through what is behind it.
    let row = json!({"id": "aaaaaaa2", "type": "frame", "w": 100, "h": 100,
                     "children": [shows(json!({}))]});
    let frame = on(json!("#F6EFE3"), vec![row]);
    assert_eq!(ground(&[frame]).unwrap(), "#F6EFE3");
    // Its own other paint is nearer still.
    let frame = on(json!("#F6EFE3"), vec![shows(json!({"fill": "#17231F"}))]);
    assert_eq!(ground(&[frame]).unwrap(), "#17231F");
}

#[test]
fn what_lies_under_it_counts_and_what_is_beside_or_over_it_doesnt() {
    let plate = |id: &str, x: f64, fill: &str| json!({"id": id, "type": "ellipse", "x": x, "y": 20, "w": 80, "h": 80, "fill": fill});
    let frame = on(
        json!("#F6EFE3"),
        vec![
            plate("aaaaaaa2", 20.0, "#C8562F"),
            plate("aaaaaaa3", 120.0, "#000000"),
            shows(json!({})),
            plate("aaaaaaa4", 20.0, "#FFFFFF"),
        ],
    );
    assert_eq!(ground(&[frame]).unwrap(), "#C8562F");
}

#[test]
fn a_shade_is_mixed_with_what_is_behind_it() {
    let shade = |children: Vec<Json>| {
        json!({"id": "aaaaaaa2", "type": "frame", "w": 200, "h": 200, "opacity": 0.5,
               "fill": "#000000", "children": children})
    };
    let frame = on(json!("#FFFFFF"), vec![shade(vec![shows(json!({}))])]);
    assert_eq!(ground(&[frame]).unwrap(), "#7F7F7F");
}

#[test]
fn a_picture_or_a_gradient_is_no_colour() {
    let sky = json!({"paint": "linear", "from": [0, 0], "to": [0, 1],
                     "stops": [["#FFFFFF", 0], ["#3D7BFF", 1]]});
    assert_eq!(ground(&[on(sky.clone(), vec![shows(json!({}))])]), None);
    // Unless there is something solid on it.
    let card = json!({"id": "aaaaaaa2", "type": "frame", "x": 20, "y": 20, "w": 120, "h": 120,
                      "fill": "#FFFFFF", "children": [shows(json!({}))]});
    assert_eq!(ground(&[on(sky, vec![card])]).unwrap(), "#FFFFFF");
}

#[test]
fn a_layer_that_doesnt_show_it_has_none() {
    let plain = json!({"id": "aaaaaaa9", "type": "rect", "w": 40, "h": 40, "fill": "#FFFFFF"});
    assert_eq!(ground(&[plain]), None);
}
