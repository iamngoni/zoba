//
//  Zoba
//  hit_tests.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for which layers are at a point.

use serde_json::{Value as Json, json};

use crate::testing::{page, screen, view};

/// The layers at points of a page with one frame, by the start of their IDs.
fn at(layers: &[Json], points: &[(f64, f64)]) -> Vec<String> {
    let view = view(layers);
    points
        .iter()
        .map(|point| {
            let chain = view.at(page(), *point, 0.0);
            let names = chain.iter().map(|path| path.to_string()[..4].to_owned());
            names.collect::<Vec<_>>().join(" ")
        })
        .collect()
}

#[test]
fn the_topmost_layer_is_hit_and_everything_it_is_in() {
    let layers = [
        json!({"id": "home0001", "type": "frame", "w": 200, "h": 200, "children": [
            {"id": "card0001", "type": "frame", "x": 10, "y": 10, "w": 100, "h": 100,
             "fill": "#FFFFFF", "children": [
                {"id": "rent0001", "type": "text", "x": 5, "y": 5, "text": "Rent"},
            ]},
            {"id": "over0001", "type": "rect", "x": 80, "y": 80, "w": 60, "h": 60,
             "fill": "#17231F"},
        ]}),
        json!({"id": "side0001", "type": "frame", "x": 300, "w": 50, "h": 50}),
    ];
    let points = [
        (20.0, 20.0),
        (50.0, 50.0),
        (90.0, 90.0),
        (180.0, 20.0),
        (250.0, 20.0),
        (320.0, 20.0),
    ];
    let expected = [
        "home card rent",
        "home card",
        "home over",
        // A screen can be picked up where it is empty, but nothing can be
        // where there is nothing at all.
        "home",
        "",
        "",
    ];
    assert_eq!(at(&layers, &points), expected);
}

#[test]
fn what_cannot_be_seen_is_not_hit() {
    let layers = [json!({
        "id": "home0001", "type": "frame", "w": 100, "h": 100, "clip": true, "children": [
            {"id": "0ut00001", "type": "rect", "x": 80, "w": 60, "h": 20, "fill": "#17231F"},
            {"id": "l0ck0001", "type": "rect", "y": 20, "w": 20, "h": 20, "fill": "#17231F",
             "locked": true},
            {"id": "clear001", "type": "rect", "y": 40, "w": 20, "h": 20, "fill": "#17231F",
             "opacity": 0},
        ],
    })];
    let points = [(90.0, 10.0), (110.0, 10.0), (10.0, 30.0), (10.0, 50.0)];
    assert_eq!(at(&layers, &points), ["home 0ut0", "", "home", "home"]);
}

#[test]
fn layers_are_only_there_where_their_mask_is() {
    let layers = [json!({
        "id": "home0001", "type": "frame", "w": 100, "h": 100, "children": [
            {"id": "bel0w001", "type": "rect", "w": 100, "h": 100, "fill": "#FFFFFF"},
            {"id": "mask0001", "type": "ellipse", "w": 60, "h": 60, "mask": true},
            {"id": "ph0t0001", "type": "rect", "w": 100, "h": 100, "fill": "#17231F"},
        ],
    })];
    let points = [(30.0, 30.0), (2.0, 2.0), (90.0, 90.0)];
    assert_eq!(
        at(&layers, &points),
        ["home ph0t", "home bel0", "home bel0"]
    );
}

#[test]
fn turned_and_joined_layers_are_where_they_look() {
    let layers = [
        json!({"id": "turn0001", "type": "frame", "w": 100, "h": 20, "rotate": 90,
               "fill": "#FFFFFF", "children": [
            {"id": "end00001", "type": "rect", "x": 80, "w": 20, "h": 20, "fill": "#17231F"},
        ]}),
        json!({"id": "j0in0001", "type": "group", "x": 200, "combine": "union",
               "fill": "#17231F", "children": [
            {"id": "part0001", "type": "rect", "w": 20, "h": 20, "fill": "#17231F"},
        ]}),
    ];
    let points = [(50.0, 50.0), (50.0, -30.0), (5.0, 10.0), (210.0, 10.0)];
    assert_eq!(at(&layers, &points), ["turn end0", "turn", "", "j0in"]);
    let view = view(&[
        json!({"id": "l1ne0001", "type": "path", "d": "M0 0L40 0", "w": 40, "h": 0,
                             "stroke": {"fill": "#17231F", "width": 1}}),
    ]);
    assert!(view.at(page(), (20.0, 3.0), 0.0).is_empty());
    assert_eq!(view.at(page(), (20.0, 3.0), 4.0).len(), 1);
}

#[test]
fn some_layers_can_be_looked_through() {
    let view = view(&[screen("scrnAAAA", 0.0)]);
    let all = view.at(page(), (50.0, 80.0), 0.0);
    assert_eq!(all.len(), 2);
    let card = all[1].clone();
    let below = view.under(page(), (50.0, 80.0), 0.0, &|path| *path == card);
    assert_eq!(below, all[..1]);
    assert!(view.under(page(), (50.0, 80.0), 0.0, &|_| true).is_empty());
}
