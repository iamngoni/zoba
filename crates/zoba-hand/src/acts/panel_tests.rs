//
//  Zoba
//  panel_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for what the panels ask for.

use serde_json::{Value as Json, json};
use zoba_doc::{
    At, Rect,
    testing::{PAGE, id, map, path},
};
use zoba_file::{JsonMap, Path};

use crate::{Step, testing::Table};

fn each(all: &[(&str, Json)]) -> Vec<(Path, JsonMap)> {
    let own = all.iter();
    own.map(|(id, keys)| (path(id), map(keys))).collect()
}

fn boxes(all: &[(&str, [f64; 4])]) -> Vec<(Path, Rect)> {
    let own = all.iter();
    own.map(|(id, [x, y, w, h])| (path(id), Rect::new(*x, *y, *w, *h)))
        .collect()
}

fn words() -> Table {
    Table::new(&[
        json!({"id": "plain001", "type": "text", "text": "Rent is due", "size": 20}),
        json!({"id": "mixed001", "type": "text", "y": 100, "runs": [
            {"text": "Due "}, {"text": "Friday", "fill": "#FF0000"},
        ]}),
        json!({"id": "box00001", "type": "rect", "y": 200, "w": 50, "h": 50}),
    ])
}

#[test]
fn each_layer_gets_keys_of_its_own() {
    let mut table = words();
    let keys = each(&[
        ("mixed001", json!({"fill": "#0000FF"})),
        ("box00001", json!({"fill": "#00FF00", "w": 80})),
    ]);
    table.hand.set_each("the fill", &keys);
    table.take_in();
    assert_eq!(table.made, ["Changed the fill of 2 layers"]);
    assert_eq!(table.keys("mixed001")["text"], "Due Friday");
    assert_eq!(table.keys("mixed001")["fill"], "#0000FF");
    assert_eq!(table.keys("box00001")["fill"], "#00FF00");
    assert_eq!(table.keys("box00001")["w"], 80);
    // Nothing for nobody is no change.
    table.hand.set_each("the fill", &[]);
    table.take_in();
    assert_eq!(table.made.len(), 1);
}

#[test]
fn while_somebody_types_it_is_for_the_words() {
    let mut table = words();
    table.hand.write_in(&path("plain001"));
    table.hand.step(Step::Start, false);
    table.hand.step(Step::WordRight, true);
    let blue = each(&[("plain001", json!({"fill": "#0000FF"}))]);
    table.hand.set_each("the fill", &blue);
    table.take_in();
    let runs = json!([{"text": "Rent", "fill": "#0000FF"}, {"text": " is due"}]);
    assert_eq!(table.keys("plain001")["runs"], runs);
    // It is the same while it is only tried.
    let red = each(&[("plain001", json!({"fill": "#FF0000"}))]);
    table.hand.try_each("the fill", &red);
    table.take_in();
    assert_eq!(table.keys("plain001")["runs"], runs);
    table.hand.keep_tried();
    table.take_in();
    assert_eq!(table.keys("plain001")["runs"][0]["fill"], "#FF0000");
    assert_eq!(
        table.keys("plain001")["runs"][1],
        json!({"text": " is due"})
    );
    // Other layers aren't what is typed in.
    let other = each(&[("box00001", json!({"w": 70}))]);
    table.hand.set_each("the width", &other);
    table.take_in();
    assert_eq!(table.keys("box00001")["w"], 70);
}

#[test]
fn a_try_takes_the_place_of_the_last() {
    let mut table = words();
    for w in [60, 70, 80] {
        let keys = each(&[("box00001", json!({"w": w, "opacity": 0.5}))]);
        table.hand.try_each("the width", &keys);
        assert_eq!(table.place("box00001")[2], f64::from(w));
    }
    table
        .hand
        .try_each("the width", &each(&[("box00001", json!({"w": 90}))]));
    table.take_in();
    assert!(table.made.is_empty(), "nothing is written yet");
    table.hand.keep_tried();
    table.take_in();
    assert_eq!(table.made, ["Changed the width of a rectangle"]);
    assert_eq!(table.keys("box00001")["w"], 90);
    assert!(table.keys("box00001").get("opacity").is_none());
    // What isn't possible is said, and nothing changes.
    let wrong = each(&[("box00001", json!({"w": "wide"}))]);
    table.hand.try_each("the width", &wrong);
    table.hand.keep_tried();
    table.take_in();
    assert_eq!(table.refused.len(), 1);
    assert_eq!(table.keys("box00001")["w"], 90);
}

fn places() -> Table {
    Table::new(&[
        json!({"id": "card0001", "type": "frame", "x": 100, "y": 100, "w": 300, "h": 200,
        "children": [
            {"id": "plain001", "type": "rect", "x": 10, "y": 20, "w": 30, "h": 40},
            {"id": "right001", "type": "rect", "x": 10, "y": 20, "w": 30, "h": 40,
                "pin": ["right", "bottom"]},
            {"id": "wide0001", "type": "rect", "x": 10, "y": 20, "w": "fill", "h": 40},
            {"id": "group001", "type": "group", "x": 50, "y": 60, "children": [
                {"id": "one00001", "type": "rect", "w": 20, "h": 20},
                {"id": "two00001", "type": "rect", "x": 40, "y": 20, "w": 20, "h": 20},
            ]},
        ]}),
        json!({"id": "row00001", "type": "frame", "x": 500, "y": 100, "layout": "row", "gap": 10,
        "children": [
            {"id": "first001", "type": "rect", "w": 20, "h": 20},
            {"id": "secnd001", "type": "rect", "w": 20, "h": 20},
        ]}),
    ])
}

#[test]
fn layers_are_put_where_the_numbers_say() {
    let mut table = places();
    let at = |table: &mut Table, id: &str, to: [f64; 4]| {
        table.hand.put_at(&boxes(&[(id, to)]));
        table.take_in();
        table.place(id)
    };
    let place = at(&mut table, "plain001", [15.0, 25.0, 30.0, 40.0]);
    assert_eq!(place, [115.0, 125.0, 30.0, 40.0]);
    assert_eq!(table.made, ["Moved a rectangle"]);
    let place = at(&mut table, "plain001", [15.0, 25.0, 60.0, 40.0]);
    assert_eq!(place, [115.0, 125.0, 60.0, 40.0]);
    assert_eq!(table.made[1], "Resized a rectangle");
    // From the right and the bottom it still says how far that is.
    let place = at(&mut table, "right001", [200.0, 100.0, 30.0, 40.0]);
    assert_eq!(place, [300.0, 200.0, 30.0, 40.0]);
    assert_eq!(table.keys("right001")["x"], 70);
    assert_eq!(table.keys("right001")["y"], 60);
    // A height alone leaves a width that fills what it is in.
    let place = at(&mut table, "wide0001", [10.0, 20.0, 280.0, 60.0]);
    assert_eq!(place, [110.0, 120.0, 280.0, 60.0]);
    assert_eq!(table.keys("wide0001")["w"], "fill");
    // What is in a group grows with it.
    let place = at(&mut table, "group001", [50.0, 60.0, 120.0, 80.0]);
    assert_eq!(place, [150.0, 160.0, 120.0, 80.0]);
    assert_eq!(table.place("two00001"), [230.0, 200.0, 40.0, 40.0]);
    // In a layout only the size is its own.
    let place = at(&mut table, "secnd001", [30.0, 0.0, 50.0, 20.0]);
    assert_eq!(place, [530.0, 100.0, 50.0, 20.0]);
    assert!(table.keys("secnd001").get("x").is_none());
    table.hand.put_at(&[]);
    table.take_in();
    assert_eq!(table.made.len(), 6);
}

#[test]
fn a_place_that_is_tried_starts_from_what_was_there() {
    let mut table = places();
    for x in [70.0, 95.0, 130.0] {
        let to = boxes(&[
            ("plain001", [x, 20.0, 30.0, 40.0]),
            ("group001", [x, 60.0, 120.0, 80.0]),
        ]);
        table.hand.try_put_at(&to);
        assert_eq!(table.at("plain001"), (100.0 + x, 120.0));
        assert_eq!(table.place("group001"), [100.0 + x, 160.0, 120.0, 80.0]);
        assert_eq!(table.place("two00001"), [180.0 + x, 200.0, 40.0, 40.0]);
    }
    table.take_in();
    assert!(table.made.is_empty());
    table.hand.keep_tried();
    table.take_in();
    assert_eq!(table.made, ["Resized 2 layers"]);
    assert_eq!(table.place("two00001"), [310.0, 200.0, 40.0, 40.0]);
}

#[test]
fn layers_are_named() {
    let mut table = places();
    table.hand.name(&path("card0001"), "  Bill  ");
    table.take_in();
    assert_eq!(table.keys("card0001")["name"], "Bill");
    assert_eq!(table.made, ["Renamed a frame to Bill"]);
    // The same name again is no change.
    table.hand.name(&path("card0001"), "Bill");
    table.take_in();
    assert_eq!(table.made.len(), 1);
    table.hand.name(&path("card0001"), " ");
    table.take_in();
    assert!(table.keys("card0001").get("name").is_none());
    assert_eq!(table.made[1], "Took the name of Bill away");
}

#[test]
fn other_things_of_the_design_are_changed() {
    let mut table = places();
    let ink = map(&json!({"ink": "#112233"}));
    assert!(
        table
            .hand
            .edit("Made a colour", |draft| draft.set_vars(&ink))
    );
    table.take_in();
    assert_eq!(table.made, ["Made a colour"]);
    assert!(table.doc.var("ink").is_some());
    let missing = path("gone0001");
    assert!(!table.hand.edit("Took a layer out", |draft| {
        draft.update(&missing, &JsonMap::new())
    }));
    table.take_in();
    assert_eq!(table.refused.len(), 1);
    assert_eq!(table.made.len(), 1);
}

#[test]
fn a_change_that_is_not_about_layers_can_be_tried() {
    let mut table = places();
    let color = |value: &str| json!({"ink": value}).as_object().unwrap().clone();
    table
        .hand
        .edit("Added a colour", |draft| draft.set_vars(&color("#111111")));
    table.take_in();
    for value in ["#222222", "#333333"] {
        table
            .hand
            .try_edit("Changed ink", |draft| draft.set_vars(&color(value)));
        table.take_in();
    }
    let shown = |table: &Table| {
        let ink = table.hand.view().doc().var("ink").unwrap();
        ink.value.to_json().as_str().unwrap().to_owned()
    };
    assert_eq!(shown(&table), "#333333");
    assert_eq!(table.made, ["Added a colour"]);
    table.hand.keep_tried();
    table.take_in();
    assert_eq!(table.made, ["Added a colour", "Changed ink"]);
    assert_eq!(shown(&table), "#333333");
}

#[test]
fn another_design_becomes_a_library() {
    let mut table = places();
    for file in ["../kits/My kit.zob", "other/My:kit.zob", "kits/.zob"] {
        assert!(table.hand.use_library(file));
        table.take_in();
    }
    let all = |table: &Table| -> Vec<String> {
        let all = table.doc.libraries().iter();
        all.map(|own| format!("{} {}", own.name, own.file))
            .collect()
    };
    assert_eq!(
        all(&table),
        [
            "My-kit ../kits/My kit.zob",
            "My-kit-2 other/My:kit.zob",
            "library kits/.zob"
        ]
    );
    // It is there once, whatever it is called.
    assert!(!table.hand.use_library("../kits/My kit.zob"));
    table.take_in();
    assert_eq!(
        table.told,
        ["This design uses that already. It is called My-kit."]
    );
    assert!(table.hand.move_library("My-kit-2", "new.zob"));
    table.take_in();
    assert_eq!(all(&table)[1], "My-kit-2 new.zob");
    assert_eq!(
        table.made,
        [
            "Started using the library My-kit",
            "Started using the library My-kit-2",
            "Started using the library library",
            "Used another file for the library My-kit-2",
        ]
    );
}

#[test]
fn layers_move_to_another_place_in_the_list() {
    let mut table = places();
    let put = |table: &mut Table, ids: &[&str], into: &str, at: At| {
        table.pick(ids);
        table.hand.put_in(&path(into), at);
        table.take_in();
    };
    // Several keep the order they had, wherever they go.
    let ids = ["wide0001", "plain001"];
    put(&mut table, &ids, "card0001", At::After(id("group001")));
    let order = ["right001", "group001", "plain001", "wide0001"];
    assert_eq!(table.doc_order("card0001"), order);
    assert_eq!(table.made, ["Moved 2 layers"]);
    put(&mut table, &ids, "card0001", At::Before(id("right001")));
    let order = ["plain001", "wide0001", "right001", "group001"];
    assert_eq!(table.doc_order("card0001"), order);
    let ids = ["group001", "wide0001"];
    put(&mut table, &ids, "card0001", At::Start);
    let order = ["wide0001", "group001", "plain001", "right001"];
    assert_eq!(table.doc_order("card0001"), order);
    put(&mut table, &ids, "card0001", At::End);
    let order = ["plain001", "right001", "wide0001", "group001"];
    assert_eq!(table.doc_order("card0001"), order);
    assert_eq!(table.at("wide0001"), (110.0, 120.0), "it stays put");
    // Beside itself, or with nothing selected, there is nothing to do.
    let made = table.made.len();
    put(&mut table, &ids, "card0001", At::Before(id("wide0001")));
    put(&mut table, &[], "card0001", At::Start);
    assert_eq!(table.made.len(), made);
}

#[test]
fn a_layer_stays_where_it_is_when_it_is_put_into_something_else() {
    let mut table = places();
    let before = table.place("plain001");
    table.pick(&["plain001"]);
    table.hand.put_in(&path(PAGE), At::End);
    table.take_in();
    assert_eq!(table.parent("plain001"), PAGE);
    assert_eq!(table.place("plain001"), before);
    table.hand.put_in(&path("card0001"), At::Start);
    table.take_in();
    assert_eq!(table.doc_order("card0001")[0], "plain001");
    assert_eq!(table.place("plain001"), before);
    // A layout says where it goes.
    table
        .hand
        .put_in(&path("row00001"), At::Before(id("secnd001")));
    table.take_in();
    assert_eq!(table.place("plain001"), [530.0, 100.0, 30.0, 40.0]);
    assert!(table.keys("plain001").get("x").is_none());
    // Nothing can be put into itself.
    table.pick(&["card0001"]);
    table.hand.put_in(&path("group001"), At::End);
    table.take_in();
    assert_eq!(table.refused.len(), 1);
}

#[test]
fn a_layer_that_is_hidden_moves_too() {
    let mut table = Table::new(&[
        json!({"id": "card0001", "type": "frame", "w": 100, "h": 100, "children": [
            {"id": "gone0001", "type": "rect", "w": 10, "h": 10, "hidden": true},
        ]}),
        json!({"id": "card0002", "type": "frame", "x": 200, "w": 100, "h": 100}),
    ]);
    table.pick(&["gone0001"]);
    assert_eq!(table.picked(), ["gone0001"]);
    table.hand.put_in(&path("card0002"), At::End);
    table.take_in();
    assert_eq!(table.parent("gone0001"), "card0002");
    assert_eq!(table.keys("gone0001")["w"], 10);
}
