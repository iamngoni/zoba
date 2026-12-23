//
//  Zoba
//  script_tests.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use std::collections::HashSet;

use zoba_file::{Id, Layer};
use zoba_layout::testing::Plain;

use super::*;
use crate::ids::zoba_id;

fn draw(nodes: Json, variables: Json) -> Drawn {
    let Json::Object(variables) = variables else {
        panic!("variables are an object")
    };
    drawn(nodes, "s33d0001", &variables, &mut Plain::default()).expect("layers")
}

/// The layers without their IDs, and what the report says.
fn layers(nodes: Json, variables: Json) -> (Vec<Json>, Vec<String>) {
    let drawn = draw(nodes, variables);
    let plain = |layer: &Layer| {
        let mut json = Json::Object(layer.to_json());
        for key in ["layer", "in"] {
            json.as_object_mut().expect("a layer").shift_remove(key);
        }
        json
    };
    let notes = drawn.report.notes.iter().map(ToString::to_string);
    (
        drawn.page.layers.iter().map(plain).collect(),
        notes.collect(),
    )
}

#[test]
fn reads_nodes_the_way_a_file_does() {
    let (made, notes) = layers(
        json!([
            {"type": "path", "x": 0, "y": 2, "width": 40, "height": 20, "viewBox": [0, 0, 40, 20], "geometry": "M0 0L40 20", "stroke": "#112233", "strokeWidth": 1.5, "strokeLinecap": "round"},
            {"type": "text", "content": "$5", "fill": "$ink", "fontSize": 12},
            {"type": "rectangle", "width": 10, "height": 10, "rotation": 90, "opacity": "$half"},
        ]),
        json!({"ink": {"type": "color", "value": "#445566"}, "half": {"type": "number", "value": 50}}),
    );
    assert_eq!(notes, [""; 0]);
    assert_eq!(
        made[0],
        json!({"type": "path", "y": 2, "w": 40, "h": 20, "d": "M0 0L40 20", "box": [0, 0, 40, 20], "stroke": {"paint": "#112233", "width": 1.5, "align": "center", "cap": "round"}})
    );
    assert_eq!(
        (&made[1]["text"], &made[1]["fill"], &made[1]["size"]),
        (&json!("$5"), &json!("$ink"), &json!(12))
    );
    assert_eq!(
        (&made[2]["rotate"], &made[2]["y"], &made[2]["opacity"]),
        (&json!(-90), &json!(-10), &json!("$half/fraction"))
    );
    let drawn = draw(
        json!([{"type": "rectangle", "opacity": "$half"}]),
        json!({"half": {"type": "number", "value": 50}}),
    );
    let names: Vec<_> = drawn.vars.iter().map(|var| &*var.name).collect();
    assert_eq!(names, ["half", "half/fraction"]);
}

#[test]
fn takes_one_node_or_none() {
    let count = |nodes: Json| draw(nodes, json!({})).page.layers.len();
    assert_eq!(count(json!({"type": "rectangle"})), 1);
    assert_eq!(count(json!([])), 0);
    assert_eq!(count(Json::Null), 0);
    assert_eq!(count(json!([null, 3, {"name": "no type"}])), 0);
    for wrong in [json!("M0 0"), json!(3), json!(true)] {
        let made = drawn(wrong, "s", &JsonMap::new(), &mut Plain::default());
        assert!(made.is_none());
    }
}

#[test]
fn gives_every_layer_an_id_of_its_own() {
    let nodes = json!([
        {"type": "frame", "id": "same1", "children": [{"type": "rectangle", "id": "same1"}, {"type": "rectangle"}]},
        {"type": "rectangle", "id": "same1"},
    ]);
    let ids = |seed: &str| -> Vec<Id> {
        let drawn = drawn(nodes.clone(), seed, &JsonMap::new(), &mut Plain::default());
        let page = drawn.expect("layers").page;
        let layers = page.layers.iter().map(|layer| layer.id);
        layers.chain([page.page.id]).collect()
    };
    let first = ids("s33d0001");
    assert_eq!(first, ids("s33d0001"), "the same each time");
    let all: HashSet<_> = first.iter().chain(&ids("s33d0002")).copied().collect();
    assert_eq!(all.len(), 10);
}

#[test]
fn shows_components_of_the_design_and_its_own() {
    let drawn = draw(
        json!([
            {"type": "ref", "ref": "card1", "x": 10, "width": 50},
            {"type": "frame", "id": "dot", "reusable": true, "width": 4, "height": 4},
            {"type": "ref", "ref": "dot", "x": 20},
        ]),
        json!({}),
    );
    assert_eq!(drawn.report.notes, []);
    let of = |at: usize| drawn.page.layers[at].to_json()["of"].clone();
    assert_eq!(of(0), json!(zoba_id("card1").to_string()));
    assert_eq!(of(2), json!(drawn.page.layers[1].id.to_string()));
}

#[test]
fn says_what_it_cannot_bring() {
    let (_, notes) = layers(
        json!([{"type": "rectangle", "name": "Photo", "fill": {"type": "image", "url": "./photo.png"}}]),
        json!({}),
    );
    assert_eq!(
        notes,
        ["A file couldn't be brought in: a script can't bring in files of its own (./photo.png)"]
    );
}

#[test]
fn survives_nodes_without_end() {
    let mut node = json!({"type": "frame"});
    for _ in 0..400 {
        node = json!({"type": "frame", "children": [node]});
    }
    let layers = draw(json!([node]), json!({})).page.layers;
    assert!((100..400).contains(&layers.len()), "{}", layers.len());
}
