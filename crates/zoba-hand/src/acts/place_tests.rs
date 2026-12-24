//
//  Zoba
//  place_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for the order of layers and for moving them without the pointer.

use proptest::prelude::*;
use serde_json::{Value as Json, json};

use crate::{Act, testing::Table};

fn rect(id: &str, [x, y, w, h]: [i32; 4]) -> Json {
    json!({"id": id, "type": "rect", "x": x, "y": y, "w": w, "h": h, "fill": "#17231F"})
}

fn stack() -> Table {
    let layers = ["a", "b", "c", "d", "e"].map(|own| {
        let mut layer = rect(&own.repeat(8), [0, 0, 10, 10]);
        layer["hidden"] = json!(own == "c");
        layer
    });
    Table::new(&[json!({"id": "frame001", "type": "frame", "children": layers})])
}

fn order(table: &Table) -> String {
    let all = table.doc_order("frame001");
    all.iter().map(|id| &id[..1]).collect()
}

fn act(table: &mut Table, act: Act) {
    table.hand.act(act);
    table.take_in();
}

#[test]
fn layers_go_over_and_under_each_other() {
    let tries = [
        (&["aaaaaaaa"][..], Act::Forward, "bacde"),
        (&["bbbbbbbb"], Act::Forward, "acdbe"),
        (&["dddddddd"], Act::Backward, "adbce"),
        (&["aaaaaaaa", "dddddddd"], Act::Front, "bcead"),
        (&["bbbbbbbb", "eeeeeeee"], Act::Back, "beacd"),
        (&["aaaaaaaa", "bbbbbbbb"], Act::Forward, "cdabe"),
        (&["dddddddd", "eeeeeeee"], Act::Backward, "adebc"),
        (&["bbbbbbbb", "eeeeeeee"], Act::Forward, "acdbe"),
    ];
    for (picked, how, wanted) in tries {
        let mut table = stack();
        table.pick(picked);
        act(&mut table, how);
        assert_eq!(order(&table), wanted, "{how:?} {picked:?}");
    }
}

#[test]
fn what_is_at_the_front_stays_there() {
    let mut table = stack();
    table.pick(&["dddddddd", "eeeeeeee"]);
    act(&mut table, Act::Front);
    act(&mut table, Act::Forward);
    assert_eq!(order(&table), "abcde");
    assert!(table.made.is_empty(), "nothing changed: {:?}", table.made);
}

#[test]
fn the_parts_of_a_use_keep_their_order() {
    let mut table = Table::new(&[
        json!({"id": "chip0001", "type": "frame", "component": true, "children": [
            rect("part0001", [0, 0, 10, 10]), rect("part0002", [20, 0, 10, 10]),
        ]}),
        json!({"id": "use00001", "type": "use", "of": "chip0001", "x": 100}),
    ]);
    table.pick(&["use00001/part0001"]);
    act(&mut table, Act::Front);
    assert_eq!(table.refused.len(), 1);
    assert!(table.made.is_empty());
}

#[test]
fn arrow_keys_move_layers() {
    let mut table = Table::new(&[
        json!({"id": "frame001", "type": "frame", "w": 200, "h": 200, "rotate": 90, "children": [
            {"id": "turned01", "type": "rect", "x": 50, "y": 50, "w": 20, "h": 20},
            {"id": "pinned01", "type": "rect", "pin": "right", "x": 10, "y": 50, "w": 20, "h": 20},
        ]}),
        rect("loose001", [300, 0, 20, 20]),
    ]);
    let before = ["turned01", "pinned01", "loose001"].map(|id| table.at(id));
    table.pick(&["turned01", "pinned01", "loose001"]);
    table.hand.nudge((1.0, 0.0));
    table.take_in();
    table.hand.nudge((0.0, 10.0));
    table.take_in();
    for (id, was) in ["turned01", "pinned01", "loose001"].iter().zip(before) {
        assert_eq!(table.at(id), (was.0 + 1.0, was.1 + 10.0), "{id}");
    }
    assert_eq!(table.keys("pinned01")["pin"], json!(["right", "top"]));
}

#[test]
fn moves_in_a_row_are_one() {
    let mut table = Table::new(&[
        rect("loose001", [0, 0, 20, 20]),
        rect("other001", [50, 0, 20, 20]),
    ]);
    let mut groups = Vec::new();
    let mut nudge = |table: &mut Table| {
        table.hand.nudge((1.0, 0.0));
        for deed in table.hand.deeds() {
            if let crate::Deed::Edit(made) = deed {
                table.doc = made.doc.clone();
                table.revision += 1;
                groups.push(made.group);
            }
        }
        table.hand.meet(table.revision, &table.doc);
    };
    table.pick(&["loose001"]);
    nudge(&mut table);
    nudge(&mut table);
    table.pick(&["other001"]);
    nudge(&mut table);
    table.click((500.0, 500.0));
    table.pick(&["other001"]);
    nudge(&mut table);
    assert_eq!(groups[0], groups[1]);
    assert_ne!(groups[1], groups[2], "something else was selected");
    assert_ne!(groups[2], groups[3], "the pointer was used in between");
    assert!(groups.iter().all(Option::is_some));
}

#[test]
fn in_a_layout_arrow_keys_change_places() {
    let row = |mode: &str| {
        Table::new(&[
            json!({"id": "frame001", "type": "frame", "layout": mode, "columns": 2, "children": [
                rect("aaaaaaaa", [0, 0, 10, 10]),
                {"id": "free0001", "type": "rect", "place": "free", "w": 5, "h": 5},
                rect("bbbbbbbb", [0, 0, 10, 10]), rect("cccccccc", [0, 0, 10, 10]), rect("dddddddd", [0, 0, 10, 10]),
            ]}),
        ])
    };
    let after = |mode: &str, picked: &[&str], by: (f64, f64)| {
        let mut table = row(mode);
        table.pick(picked);
        table.hand.nudge(by);
        table.take_in();
        order(&table).replace('f', "")
    };
    assert_eq!(after("row", &["aaaaaaaa"], (1.0, 0.0)), "bacd");
    assert_eq!(after("row", &["aaaaaaaa"], (0.0, 1.0)), "abcd");
    assert_eq!(after("row", &["aaaaaaaa"], (-1.0, 0.0)), "abcd");
    assert_eq!(after("row", &["bbbbbbbb", "cccccccc"], (1.0, 0.0)), "adbc");
    assert_eq!(after("row", &["bbbbbbbb", "cccccccc"], (-1.0, 0.0)), "bcad");
    assert_eq!(after("column", &["dddddddd"], (0.0, -10.0)), "abdc");
    assert_eq!(after("grid", &["aaaaaaaa"], (0.0, 1.0)), "bcad");
    assert_eq!(after("grid", &["dddddddd"], (0.0, -1.0)), "adbc");
    assert_eq!(after("grid", &["bbbbbbbb"], (1.0, 0.0)), "acbd");
}

#[test]
fn arrow_keys_change_sizes() {
    let mut table = Table::new(&[
        rect("loose001", [10, 10, 20, 20]),
        json!({"id": "text0001", "type": "text", "text": "Rent", "x": 100, "y": 0}),
        json!({"id": "icon0001", "type": "icon", "icon": "house", "x": 200, "y": 0}),
        json!({"id": "turned01", "type": "rect", "x": 300, "y": 0, "w": 20, "h": 40, "rotate": 90}),
    ]);
    table.pick(&["loose001", "icon0001"]);
    table.hand.grow((5.0, 0.0));
    table.take_in();
    assert_eq!(table.place("loose001"), [10.0, 10.0, 25.0, 20.0]);
    assert_eq!(
        table.place("icon0001"),
        [200.0, 0.0, 29.0, 29.0],
        "it keeps its shape"
    );
    table.hand.grow((-100.0, -100.0));
    table.take_in();
    assert_eq!(table.place("loose001"), [10.0, 10.0, 1.0, 1.0]);
    table.pick(&["turned01"]);
    let before = table.corners("turned01")[0];
    table.hand.grow((0.0, 10.0));
    table.take_in();
    assert_eq!(
        table.corners("turned01")[0],
        before,
        "from its own top left"
    );
    assert_eq!(table.place("turned01")[2], 50.0);
}

#[test]
fn layers_line_up() {
    let mut table = Table::new(&[
        rect("one00001", [0, 0, 20, 20]),
        rect("two00001", [40, 50, 40, 40]),
        rect("thr00001", [200, 100, 20, 20]),
    ]);
    table.pick(&["one00001", "two00001"]);
    act(&mut table, Act::AlignRight);
    assert_eq!(table.at("one00001"), (60.0, 0.0));
    act(&mut table, Act::AlignTop);
    assert_eq!(table.at("two00001"), (40.0, 0.0));
    table.pick(&["one00001", "two00001", "thr00001"]);
    act(&mut table, Act::AlignMiddle);
    act(&mut table, Act::SpaceAcross);
    let places = ["one00001", "two00001", "thr00001"].map(|id| table.place(id));
    let middles = places.map(|[_, y, _, h]| y + h / 2.0);
    assert!(middles.iter().all(|middle| *middle == middles[0]));
    act(&mut table, Act::Tidy);
    assert!(table.refused.is_empty());
}

#[test]
fn says_what_lining_up_needs() {
    let mut table = Table::new(&[
        json!({"id": "row00001", "type": "frame", "name": "Row", "layout": "row", "children": [
            {"id": "one00001", "type": "rect", "name": "One", "w": 5, "h": 5},
            rect("two00001", [0, 0, 5, 5]),
            rect("thr00001", [0, 0, 5, 5]),
        ]}),
        rect("loose001", [300, 0, 20, 20]),
    ]);
    table.pick(&["one00001", "two00001", "thr00001"]);
    for how in [Act::AlignLeft, Act::SpaceAcross, Act::Tidy] {
        act(&mut table, how);
    }
    assert_eq!(table.refused.len(), 3);
    assert_eq!(
        table.refused[0],
        "The layout of Row says where One is. Change its alignment or gap instead"
    );
    table.pick(&["loose001"]);
    table.refused.clear();
    for how in [Act::AlignLeft, Act::SpaceAcross, Act::Tidy] {
        assert!(!table.hand.can(how));
        act(&mut table, how);
    }
    assert_eq!(table.refused.len(), 3);
    assert!(table.made.is_empty());
}

#[test]
fn quarters_and_mirrors() {
    let mut table = Table::new(&[
        rect("one00001", [0, 0, 20, 20]),
        rect("two00001", [80, 0, 20, 40]),
    ]);
    table.pick(&["one00001", "two00001"]);
    act(&mut table, Act::TurnRight);
    assert_eq!(table.place("one00001"), [50.0, -30.0, 20.0, 20.0]);
    assert_eq!(table.place("two00001"), [30.0, 50.0, 40.0, 20.0]);
    act(&mut table, Act::TurnLeft);
    assert_eq!(table.place("two00001"), [80.0, 0.0, 20.0, 40.0]);
    assert!(table.keys("one00001").get("rotate").is_none());
    act(&mut table, Act::FlipAcross);
    assert_eq!(table.at("one00001"), (80.0, 0.0));
    assert_eq!(table.keys("one00001")["flip"], "x");
    act(&mut table, Act::FlipAcross);
    assert!(table.keys("one00001").get("flip").is_none());
    act(&mut table, Act::FlipDown);
    assert_eq!(table.at("one00001"), (0.0, 20.0));
    table.hand.turn_to_angle(-30.0);
    table.take_in();
    assert_eq!(table.keys("two00001")["rotate"], -30);
}

#[test]
fn another_pin_moves_nothing() {
    let mut table = Table::new(&[
        json!({"id": "frame001", "type": "frame", "w": 200, "h": 100, "children": [
            rect("one00001", [20, 10, 20, 20]),
            {"id": "two00001", "type": "rect", "pin": "bottom-right", "x": 5, "y": 5, "w": 20, "h": 20},
        ]}),
    ]);
    let before = ["one00001", "two00001"].map(|id| table.at(id));
    table.pick(&["one00001", "two00001"]);
    for pin in ["bottom-right", "center", "top-left", "bottom-right"] {
        table.hand.pin(pin);
        table.take_in();
        assert_eq!(
            ["one00001", "two00001"].map(|id| table.at(id)),
            before,
            "{pin}"
        );
    }
    let keys = table.keys("one00001");
    assert_eq!((&keys["x"], &keys["y"]), (&json!(160), &json!(70)));
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 100,
        rng_seed: proptest::test_runner::RngSeed::Fixed(24),
        ..ProptestConfig::default()
    })]

    /// Whatever the order, layers are only moved past each other.
    #[test]
    fn no_layer_is_lost_or_passed_twice(
        picked in prop::collection::btree_set(0..5_usize, 1..5),
        hows in prop::collection::vec(0..4_usize, 1..6),
    ) {
        let mut table = stack();
        let names = ["aaaaaaaa", "bbbbbbbb", "cccccccc", "dddddddd", "eeeeeeee"];
        let own: Vec<&str> = picked.iter().map(|at| names[*at]).collect();
        let keep = |order: &str, is_own: bool| -> String {
            order.chars().filter(|id| own.iter().any(|name| name.starts_with(*id)) == is_own).collect()
        };
        let start = order(&table);
        table.pick(&own);
        for how in hows {
            act(&mut table, [Act::Forward, Act::Backward, Act::Front, Act::Back][how]);
        }
        let end = order(&table);
        prop_assert_eq!(keep(&start, true), keep(&end, true), "their own order stays");
        prop_assert_eq!(keep(&start, false), keep(&end, false), "that of the others too");
        table.doc.check().unwrap();
    }
}
