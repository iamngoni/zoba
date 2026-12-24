//
//  Zoba
//  place_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for where layers are and how big.

use serde_json::{Value as Json, json};
use zoba_doc::testing::map;
use zoba_hand::Act;

use crate::{
    inspect::{Did, Shows},
    testing::Table,
};

fn table() -> Table {
    let mut table = Table::new(&[
        json!({"id": "box00001", "type": "frame", "x": 100, "y": 50, "w": 400, "h": 300,
        "children": [
            {"id": "one00001", "type": "rect", "x": 20, "y": 30, "w": 50, "h": 40},
            {"id": "end00001", "type": "rect", "x": 20, "y": 30, "w": 50, "h": 40,
                "pin": "bottom-right"},
            {"id": "ful00001", "type": "rect", "x": 10, "y": 200, "w": "fill", "h": 40},
        ]}),
        json!({"id": "row00001", "type": "frame", "x": 600, "w": 400, "layout": "row",
        "gap": 10, "padding": 10, "children": [
            {"id": "in000001", "type": "rect", "w": 50, "h": 40},
            {"id": "in000002", "type": "rect", "w": "fill", "h": 60},
            {"id": "lab00001", "type": "text", "text": "Rent"},
        ]}),
    ]);
    let vars = map(&json!({"column": 320, "ink": "#111111"}));
    table.edit(|draft| draft.set_vars(&vars));
    table
}

fn keys(table: &Table, id: &str, wanted: &[&str]) -> Json {
    let all = table.keys(id);
    wanted.iter().map(|key| all[*key].clone()).collect()
}

#[test]
fn places_and_sizes_are_what_one_sees() {
    let mut table = table();
    let said = |table: &mut Table| ["x", "y", "w", "h"].map(|cell| table.said(cell));
    table.pick(&["one00001"]);
    assert_eq!(said(&mut table), ["X 20", "Y 30", "W 50", "H 40"]);
    // Placed from the bottom right, but still measured from the top left.
    table.pick(&["end00001"]);
    assert_eq!(said(&mut table), ["X 330", "Y 230", "W 50", "H 40"]);
    table.pick(&["ful00001"]);
    assert_eq!(said(&mut table), ["X 10", "Y 200", "W Fill (380)", "H 40"]);
    // A layout says where these are.
    table.pick(&["in000002"]);
    assert!(said(&mut table)[0].ends_with(" off"));
    assert_eq!(table.said("h"), "H 60");
    table.pick(&["row00001"]);
    assert_eq!(table.said("h"), "H Hug (80)");
}

#[test]
fn a_typed_place_is_measured_the_way_it_is_shown() {
    let mut table = table();
    table.pick(&["end00001"]);
    assert!(table.typed("x", "300"));
    assert_eq!(table.said("x"), "X 300");
    // It is still placed from the right.
    assert_eq!(
        keys(&table, "end00001", &["x", "pin"]),
        json!([50, ["right", "bottom"]])
    );
    assert!(table.typed("w", "100"));
    assert_eq!(
        (table.said("x"), table.said("w")),
        ("X 300".into(), "W 100".into())
    );
    assert!(table.typed("y", "+10"));
    assert_eq!(table.said("y"), "Y 240");
    assert!(table.answer("h", &Did::By(-50.0)));
    assert_eq!(table.said("h"), "H 0");
    // One that fills keeps filling when it is moved.
    table.pick(&["ful00001"]);
    assert!(table.typed("x", "30"));
    assert_eq!(table.said("x"), "X 30");
    assert!(!table.typed("x", "left"));
    assert!(!table.answer("x", &Did::Chose(1)));
}

#[test]
fn each_is_moved_by_itself() {
    let mut table = table();
    table.pick(&["one00001", "ful00001"]);
    assert_eq!(table.said("x"), "X Mixed");
    assert!(table.typed("x", "+5"));
    assert_eq!(keys(&table, "one00001", &["x"]), json!([25]));
    assert_eq!(keys(&table, "ful00001", &["x"]), json!([15]));
    assert_eq!(table.made, ["Moved 2 layers"]);
}

#[test]
fn sizes_have_words() {
    let mut table = table();
    let own = |table: &Table| table.keys("lab00001")["w"].clone();
    table.pick(&["lab00001"]);
    assert_eq!(&*table.cell("w").field().unwrap().text, "Hug");
    for (typed, kept) in [
        ("fill", json!("fill")),
        ("Hug", Json::Null),
        ("120", json!(120)),
        ("auto", Json::Null),
        ("$column", json!("$column")),
        ("", Json::Null),
    ] {
        assert!(table.typed("w", typed) || typed.is_empty(), "{typed}");
        assert_eq!(own(&table), kept, "{typed}");
    }
    assert!(table.typed("w", "$column"));
    assert_eq!(table.said("w"), "W $column (320)");
    assert!(!table.typed("w", "$ink"));
    // From a variable or a word on to a number.
    assert!(table.answer("w", &Did::By(8.0)));
    assert_eq!(own(&table), 328);
}

#[test]
fn the_size_something_has_now_can_be_kept() {
    let mut table = table();
    // It fills 380 of its frame, and that is what is typed.
    table.pick(&["ful00001"]);
    assert!(table.typed("w", "380"));
    assert_eq!(table.keys("ful00001")["w"], json!(380));
    // The same for what hugs, and for what follows a variable.
    table.pick(&["row00001"]);
    assert!(table.typed("h", "80"));
    assert_eq!(table.keys("row00001")["h"], json!(80));
    table.pick(&["one00001"]);
    assert!(table.typed("w", "$column"));
    assert!(table.typed("w", "320"));
    assert_eq!(table.keys("one00001")["w"], json!(320));
    // Each keeps its own when they differ.
    table.pick(&["ful00001", "row00001"]);
    assert!(table.typed("h", "fill") || table.typed("h", "hug"));
}

#[test]
fn sizes_have_limits() {
    let mut table = table();
    table.pick(&["in000002"]);
    let panel = table.panel();
    assert!(panel.cell("minW").is_none());
    assert!(table.typed("w", "min 100"));
    assert!(table.typed("w", "max 200"));
    assert_eq!(
        keys(&table, "in000002", &["w", "minW", "maxW"]),
        json!(["fill", 100, 200])
    );
    assert_eq!(table.said("w"), "W Fill (200)");
    assert_eq!(table.said("maxW"), "At most 200");
    assert!(table.typed("maxW", ""));
    assert!(table.panel().cell("maxW").is_none());
    assert!(table.typed("h", "min 80"));
    assert_eq!(table.said("minH"), "At least 80");
    assert!(!table.typed("h", "min wide"));
}

#[test]
fn sizes_offer_what_makes_sense() {
    let mut table = table();
    let offers = |table: &mut Table, cell: &str, words: &str| -> Vec<String> {
        let all = table.cell(cell).offers(words);
        all.iter().map(|offer| offer.words.to_string()).collect()
    };
    table.pick(&["row00001"]);
    assert_eq!(
        offers(&mut table, "w", ""),
        ["hug", "400", "min 400", "max 400"]
    );
    table.pick(&["in000002"]);
    assert_eq!(
        offers(&mut table, "h", ""),
        ["fill", "60", "min 60", "max 60"]
    );
    assert_eq!(offers(&mut table, "h", "fi"), ["fill"]);
    table.pick(&["lab00001"]);
    assert_eq!(offers(&mut table, "w", "")[..2], ["fill", "hug"]);
    assert!(!table.cell("x").has_offers());
}

#[test]
fn a_layer_leaves_its_layout_without_moving() {
    let mut table = table();
    table.pick(&["in000002"]);
    assert_eq!(table.said("place"), "Placed by the layout [x]");
    assert!(table.panel().cell("pin").is_none());
    assert!(table.panel().cell("line-up").is_none());
    let was = [table.said("x"), table.said("y")].map(|own| own.replace(" off", ""));
    assert!(table.answer("place", &Did::Switched(false)));
    assert_eq!([table.said("x"), table.said("y")], was);
    assert_eq!(table.said("place"), "Placed by the layout [ ]");
    assert_eq!(table.said("pin"), "[From the top left]");
    // From another side, it stays where it is as well.
    assert!(table.answer("pin", &Did::Chose(8)));
    assert_eq!([table.said("x"), table.said("y")], was);
    assert_eq!(table.said("pin"), "[From the bottom right]");
    assert!(table.answer("place", &Did::Switched(true)));
    assert_eq!(
        keys(&table, "in000002", &["place", "pin", "w"]),
        json!([null, null, "fill"])
    );
}

#[test]
fn layers_are_lined_up() {
    let mut table = table();
    table.pick(&["row00001"]);
    // One layer on the page has nothing to line up with.
    assert!(table.panel().cell("line-up").is_none());
    table.pick(&["one00001"]);
    let Shows::Acts(acts) = table.cell("line-up").shows else {
        panic!("not buttons");
    };
    assert_eq!(acts.len(), 6);
    assert!(table.answer("line-up", &Did::Chose(2)));
    assert_eq!(table.said("x"), "X 350");
    assert!(!table.answer("line-up", &Did::Chose(9)));
    table.pick(&["one00001", "end00001", "ful00001"]);
    let Shows::Acts(acts) = table.cell("line-up").shows else {
        panic!("not buttons");
    };
    assert_eq!(acts[6..], [Act::SpaceAcross, Act::SpaceDown]);
}

#[test]
fn what_covers_columns_of_a_grid() {
    let mut table = Table::new(
        &[json!({"id": "grd00001", "type": "frame", "layout": "grid",
        "columns": 3, "w": 300, "children": [
            {"id": "one00001", "type": "rect", "w": "fill", "h": 40},
            {"id": "two00001", "type": "rect", "w": "fill", "h": 40}]})],
    );
    table.pick(&["one00001"]);
    let said = |table: &mut Table| ["span.0", "span.1"].map(|cell| table.said(cell));
    assert_eq!(said(&mut table), ["Columns 1", "Rows 1"]);
    assert!(table.typed("span.0", "2"));
    assert_eq!(said(&mut table), ["Columns 2", "Rows 1"]);
    assert_eq!(table.said("w"), "W Fill (200)");
    assert!(table.answer("span.1", &Did::By(2.0)));
    assert_eq!(table.keys("one00001")["span"], json!([2, 3]));
    // There are no halves, and there is always one.
    assert!(table.typed("span.1", "5/2"));
    assert_eq!(table.said("span.1"), "Rows 3");
    assert!(table.typed("span.1", ""));
    assert!(table.typed("span.0", "0"));
    assert_eq!(table.keys("one00001")["span"], Json::Null);
    assert!(!table.cell("span.0").can_follow());
    // Layers in different places have no such field.
    table.pick(&["one00001", "grd00001"]);
    assert!(table.panel().cell("span.0").is_none());
    assert!(table.panel().cell("place").is_none());
}

#[test]
fn a_group_moves_with_what_is_in_it() {
    let mut table = Table::new(
        &[json!({"id": "grp00001", "type": "group", "x": 10, "y": 10,
        "children": [
            {"id": "one00001", "type": "rect", "x": 5, "y": 5, "w": 50, "h": 40},
            {"id": "two00001", "type": "rect", "x": 105, "y": 5, "w": 50, "h": 40}]})],
    );
    table.pick(&["grp00001"]);
    let said = |table: &mut Table| ["x", "y", "w", "h"].map(|cell| table.said(cell));
    assert_eq!(said(&mut table), ["X 15", "Y 15", "W 150", "H 40"]);
    assert!(table.typed("x", "115"));
    assert_eq!(table.said("x"), "X 115");
    assert_eq!(table.keys("one00001")["x"], 5);
}

#[test]
fn a_hidden_layer_has_no_place_to_type() {
    let mut table = Table::new(&[json!({"id": "one00001", "type": "rect", "x": 5, "w": 50,
        "h": 40, "hidden": true})]);
    table.pick(&["one00001"]);
    assert!(table.cell("x").field().unwrap().is_off);
    assert!(!table.typed("x", "10"));
}

#[test]
fn dragging_a_label_shows_and_then_makes_one_change() {
    let mut table = table();
    table.pick(&["one00001"]);
    let cell = table.cell("x");
    for by in 1..=20 {
        let change = cell.write(&Did::By(f64::from(by))).unwrap();
        assert!(change.try_out(&mut table.hand));
    }
    assert!(table.made.is_empty());
    let shown = table
        .hand
        .view()
        .doc()
        .layer("one00001".parse().unwrap())
        .unwrap();
    assert_eq!(shown.to_json()["x"], 40);
    table.hand.keep_tried();
    table.take_in();
    assert_eq!(table.keys("one00001")["x"], 40);
    assert_eq!(table.made.len(), 1);
    // Something from the menus can't be shown first.
    let change = table.cell("line-up").write(&Did::Chose(0)).unwrap();
    assert!(!change.try_out(&mut table.hand));
}
