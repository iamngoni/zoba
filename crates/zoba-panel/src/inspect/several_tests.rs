//
//  Zoba
//  several_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for several numbers in one field.

use serde_json::{Value as Json, json};
use zoba_doc::testing::map;

use crate::{
    inspect::{Did, Room},
    testing::Table,
};

fn table() -> Table {
    let mut table = Table::new(&[
        json!({"id": "one00001", "type": "frame", "w": 200, "layout": "row", "padding": [4, 8]}),
        json!({"id": "two00001", "type": "frame", "x": 300, "w": 200, "layout": "row",
            "padding": 10}),
    ]);
    let vars = map(&json!({"space": 16, "ink": "#111111"}));
    table.edit(|draft| draft.set_vars(&vars));
    table.pick(&["one00001"]);
    table
}

#[test]
fn numbers_are_typed_the_way_css_has_them() {
    let mut table = table();
    for (typed, kept, shown) in [
        ("12", json!(12), "12"),
        ("12, 20", json!([12, 20]), "12, 20"),
        ("12 20", json!([12, 20]), "12, 20"),
        ("1, 2, 3", json!([1, 2, 3, 2]), "1, 2, 3, 2"),
        ("1 2 3 4", json!([1, 2, 3, 4]), "1, 2, 3, 4"),
        // The same twice is said once.
        ("7, 7", json!(7), "7"),
        ("20 + 4", json!(24), "24"),
        ("$space", json!("$space"), "$space (16)"),
        ("0, $space", json!([0, "$space"]), "0, $space"),
        ("-4", Json::Null, "0"),
        ("", Json::Null, "0"),
    ] {
        table.typed("padding", "3");
        assert!(table.typed("padding", typed), "{typed}");
        assert_eq!(table.keys("one00001")["padding"], kept, "{typed}");
        assert_eq!(table.said("padding"), format!("Padding {shown}"));
    }
    for typed in ["wide", "1,2,3,4,5", "$ink", "1, , 2", "$nothing"] {
        assert!(!table.typed("padding", typed), "{typed}");
    }
}

#[test]
fn each_number_goes_on_from_what_it_was() {
    let mut table = table();
    table.pick(&["one00001", "two00001"]);
    assert_eq!(table.said("padding"), "Padding Mixed");
    assert!(table.typed("padding", "+8"));
    assert_eq!(table.keys("one00001")["padding"], json!([12, 16]));
    assert_eq!(table.keys("two00001")["padding"], 18);
    assert!(table.answer("padding", &Did::By(-14.0)));
    // Not less than nothing.
    assert_eq!(table.keys("one00001")["padding"], json!([0, 2]));
    assert_eq!(table.keys("two00001")["padding"], 4);
    table.pick(&["two00001"]);
    table.typed("padding", "$space, 2");
    assert!(table.typed("padding", "*2"));
    assert_eq!(table.keys("two00001")["padding"], json!([32, 4]));
}

#[test]
fn corners_and_gaps() {
    let mut table = table();
    let kept = |table: &Table, key: &str| table.keys("one00001")[key].clone();
    for (typed, corners) in [
        ("8", json!(8)),
        ("8, 2", json!([8, 2, 8, 2])),
        ("8, 2, 4", json!([8, 2, 4, 2])),
        ("1,2,3,4", json!([1, 2, 3, 4])),
        ("", Json::Null),
    ] {
        assert!(table.typed("radius", typed), "{typed}");
        assert_eq!(kept(&table, "radius"), corners, "{typed}");
    }
    assert!(!table.typed("radius", "1 2 3 4 5"));
    assert!(table.typed("gap", "8, 12"));
    assert_eq!(kept(&table, "gap"), json!([8, 12]));
    // What is long has a line of its own.
    assert_eq!(table.cell("gap").room, Room::Whole);
    assert!(table.typed("gap", "8"));
    assert_eq!(table.cell("gap").room, Room::Half);
    assert!(!table.typed("gap", "8, 12, 4"));
    assert!(!table.answer("gap", &Did::Switched(true)));
}
