//
//  Zoba
//  layout_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for how a frame places what is in it.

use serde_json::{Value as Json, json};

use crate::{
    inspect::{Did, Shows, Spots},
    testing::Table,
};

fn table(layout: &str) -> Table {
    let mut table = Table::new(&[
        json!({"id": "box00001", "type": "frame", "w": 300, "h": 200,
        "layout": layout, "children": [
            {"id": "one00001", "type": "rect", "x": 150, "y": 20, "w": 50, "h": 40},
            {"id": "two00001", "type": "rect", "x": 20, "y": 20, "w": 50, "h": 40}]}),
    ]);
    table.pick(&["box00001"]);
    table
}

fn spots(table: &mut Table) -> Spots {
    match table.cell("align").shows {
        Shows::Spots(spots) => spots,
        shows => panic!("{shows:?}"),
    }
}

#[test]
fn a_layout_starts_from_where_things_are() {
    let mut table = table("free");
    assert_eq!(table.said("layout"), "[Free]");
    assert!(table.panel().cell("gap").is_none());
    assert!(table.answer("layout", &Did::Chose(1)));
    let keys = table.keys("box00001");
    assert_eq!(keys["layout"], "row");
    // The one on the left goes first, with the space that was between them.
    assert_eq!(keys["gap"], 80);
    let page = &table.doc.children(&"box00001".parse().unwrap());
    assert_eq!(page.first().unwrap().to_string(), "two00001");
    assert_eq!(table.said("gap"), "Gap 80");
    // On to a column, and back to places of their own.
    assert!(table.answer("layout", &Did::Chose(2)));
    assert_eq!(table.said("layout"), "[Column]");
    assert!(table.answer("layout", &Did::Chose(3)));
    assert_eq!(table.said("layout"), "[Grid]");
    assert!(table.answer("layout", &Did::Chose(0)));
    assert_eq!(table.said("layout"), "[Free]");
    assert_eq!(table.keys("box00001")["gap"], Json::Null);
}

#[test]
fn where_things_go_is_said_in_words() {
    let mut table = table("row");
    assert_eq!(table.said("align"), "Align Top");
    assert_eq!(spots(&mut table).spot, Some((0, 0)));
    let all = [
        ((1, 1), "Centre, in the middle", "center", "center"),
        ((2, 0), "Top, at the right", "end", "start"),
        ((0, 2), "Bottom", "start", "end"),
    ];
    for ((x, y), words, justify, align) in all {
        assert!(table.answer("align", &Did::Spot(x, y)));
        assert_eq!(table.said("align"), format!("Align {words}"));
        assert_eq!(spots(&mut table).spot, Some((x, y)));
        let keys = table.keys("box00001");
        let own = |key: &str, usual: &str| keys[key].as_str().unwrap_or(usual).to_owned();
        assert_eq!(
            (own("justify", "start"), own("align", "start")),
            (justify.into(), align.into())
        );
    }
    // In a column they go down, and the picks change their names.
    assert!(table.answer("layout", &Did::Chose(2)));
    assert!(table.answer("align", &Did::Spot(2, 1)));
    let own = spots(&mut table);
    assert_eq!(&*own.words, "Right, in the middle");
    assert_eq!((own.rest[0].label, own.rest[1].label), ("Down", "Across"));
    assert_eq!((own.rest[0].now, own.rest[1].now), (Some(1), Some(2)));
}

#[test]
fn things_are_spread_out_and_stretched() {
    let mut table = table("row");
    assert!(table.answer("align", &Did::ChoseIn(0, 3)));
    assert_eq!(table.keys("box00001")["justify"], "between");
    assert_eq!(table.said("align"), "Align Top, spread out");
    assert_eq!(spots(&mut table).spot, None);
    assert!(table.answer("align", &Did::ChoseIn(1, 3)));
    assert_eq!(table.said("align"), "Align Stretched, spread out");
    assert!(table.answer("align", &Did::ChoseIn(0, 5)));
    assert_eq!(table.keys("box00001")["justify"], "evenly");
    assert!(!table.answer("align", &Did::ChoseIn(1, 9)));
    assert!(!table.answer("align", &Did::ChoseIn(2, 0)));
}

#[test]
fn frames_that_differ_say_so() {
    let mut table = Table::new(&[
        json!({"id": "one00001", "type": "frame", "layout": "row", "align": "center"}),
        json!({"id": "two00001", "type": "frame", "x": 200, "layout": "row", "gap": 8}),
        json!({"id": "col00001", "type": "frame", "x": 400, "layout": "column"}),
        json!({"id": "txt00001", "type": "text", "text": "Rent", "y": 300}),
    ]);
    table.pick(&["one00001", "two00001"]);
    assert_eq!(table.said("align"), "Align Mixed");
    assert_eq!(table.said("gap"), "Gap Mixed");
    // Choosing one makes both the same.
    assert!(table.answer("align", &Did::Spot(1, 1)));
    assert_eq!(table.said("align"), "Align Centre, in the middle");
    // Without a layout in common there is only that to choose.
    table.pick(&["one00001", "col00001", "txt00001"]);
    assert_eq!(table.said("layout"), "[Mixed]");
    assert!(table.panel().cell("gap").is_none());
    assert!(table.answer("layout", &Did::Chose(1)));
    assert_eq!(table.said("layout"), "[Row]");
    assert_eq!(table.keys("txt00001")["layout"], Json::Null);
    table.pick(&["txt00001"]);
    assert!(table.panel().section("layout").is_none());
}

#[test]
fn a_grid_has_columns() {
    let mut table = table("grid");
    let own = |table: &Table| table.keys("box00001")["columns"].clone();
    assert_eq!(table.said("columns"), "Columns 2");
    for (typed, kept, shown) in [
        ("3", json!(3), "3"),
        ("1fr, 200", json!(["1fr", 200]), "1fr, 200"),
        ("hug 1fr 80", json!(["hug", "1fr", 80]), "hug, 1fr, 80"),
        ("", Json::Null, "2"),
    ] {
        assert!(table.typed("columns", typed), "{typed}");
        assert_eq!(own(&table), kept, "{typed}");
        assert_eq!(table.said("columns"), format!("Columns {shown}"));
    }
    assert!(!table.typed("columns", "wide"));
    assert!(!table.typed("columns", ","));
    assert!(table.answer("columns", &Did::By(1.0)));
    assert_eq!(own(&table), 3);
    assert!(table.answer("columns", &Did::By(-9.0)));
    assert_eq!(own(&table), 1);
    table.typed("columns", "1fr 1fr");
    assert!(!table.answer("columns", &Did::By(1.0)));
    assert!(!table.answer("columns", &Did::Switched(true)));
}
