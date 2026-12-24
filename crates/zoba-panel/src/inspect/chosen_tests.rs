//
//  Zoba
//  chosen_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for what selected layers have in common, also inside uses of
//! components and when they come from a library.

use std::{collections::BTreeMap, sync::Arc};

use serde_json::{Value as Json, json};
use zoba_doc::testing::{design, map, path};

use crate::{inspect::Did, testing::Table};

/// A library with a button that has a colour of its own, and a design that
/// uses it twice.
fn borrowed() -> Table {
    let mut library = zoba_doc::Draft::new(&design(&[
        json!({"id": "btn00001", "type": "frame", "component": true, "name": "Button",
        "layout": "row", "children": [
            {"id": "lab00001", "type": "text", "text": "Go"},
            {"id": "ico00001", "type": "icon", "icon": "star"},
        ]}),
        json!({"id": "box00001", "type": "frame", "component": true, "name": "Box", "x": 400,
            "children": [{"id": "use00009", "type": "use", "of": "btn00001"}]}),
    ]));
    let vars = json!({"accent": "#2266EE", "big": 24});
    library.set_vars(&map(&vars)).unwrap();
    let keys = json!({"fill": "$accent"});
    library.update(&path("btn00001"), &map(&keys)).unwrap();
    let keys = json!({"fill": "$accent", "size": "$big"});
    library.update(&path("lab00001"), &map(&keys)).unwrap();
    let library = library.finish().0;

    let mut draft = zoba_doc::Draft::new(&design(&[]));
    draft.add_library("kit", "kit.zob").unwrap();
    draft.link(Arc::new(BTreeMap::from([(
        "kit".into(),
        Arc::new(library),
    )])));
    let page = path("page0001");
    for (id, of, x) in [
        ("use00001", "kit:btn00001", 0),
        ("use00002", "kit:box00001", 200),
    ] {
        let json = json!({"id": id, "type": "use", "of": of, "x": x});
        draft.insert_json(&page, zoba_doc::At::End, &json).unwrap();
    }
    Table::with(draft.finish().0)
}

#[test]
fn what_a_library_says_is_named_from_here() {
    let mut table = borrowed();
    table.pick(&["use00001"]);
    assert_eq!(table.said("fill.0"), "$kit:accent (#2266EE), 100%");
    let panel = table.panel();
    assert_eq!(panel.of.as_deref(), Some("Button"));
    table.pick(&["use00001/lab00001"]);
    assert_eq!(table.said("fill.0"), "$kit:accent (#2266EE), 100%");
    assert_eq!(table.said("size"), "Size $kit:big (24)");
    assert_eq!(table.said("text"), "Go");
    // The variables of a library can be taken here too.
    let offers = table.cell("size").variables("");
    assert_eq!(&*offers[0].words, "$kit:big");

    // Typing the same again asks for the same variable.
    let typed = table.cell("size").field().unwrap().typed.to_string();
    table.typed("size", "12");
    assert_eq!(table.said("size"), "Size 12");
    assert!(table.typed("size", &typed));
    assert_eq!(table.said("size"), "Size $kit:big (24)");
}

#[test]
fn a_part_of_a_use_inside_a_component_is_known_too() {
    let mut table = borrowed();
    table.pick(&["use00002/use00009/lab00001"]);
    assert_eq!(table.said("size"), "Size $kit:big (24)");
    assert!(table.typed("size", "+6"));
    assert_eq!(table.said("size"), "Size 30");
    let own = table.keys("use00002");
    assert_eq!(own["override"]["use00009/lab00001"], json!({"size": 30}));
}

#[test]
fn a_part_goes_back_to_what_its_component_says() {
    let mut table = borrowed();
    table.pick(&["use00001/lab00001"]);
    let can_reset = |table: &mut Table, cell: &str| table.cell(cell).links().can_reset;
    assert!(!can_reset(&mut table, "text"));
    assert!(table.typed("text", "Stop"));
    assert!(can_reset(&mut table, "text"));
    assert!(!can_reset(&mut table, "size"));
    assert!(table.answer("text", &Did::Reset));
    assert_eq!(table.said("text"), "Go");
    assert_eq!(table.keys("use00001")["override"], Json::Null);
    // The use itself, too.
    table.pick(&["use00001"]);
    assert!(table.typed("fill.0", "#FF0000"));
    assert!(can_reset(&mut table, "fill.0"));
    assert!(table.answer("fill.0", &Did::Reset));
    assert_eq!(table.said("fill.0"), "$kit:accent (#2266EE), 100%");
    // Where a use is, no component says.
    table.typed("x", "40");
    assert!(!can_reset(&mut table, "x"));
}

#[test]
fn stretches_that_differ_are_mixed() {
    let mut table = Table::new(&[json!({"id": "txt00001", "type": "text", "runs": [
        {"text": "Rent "}, {"text": "now", "weight": 700, "fill": "#FF0000"}]})]);
    table.pick(&["txt00001"]);
    assert_eq!(table.said("weight"), "Mixed");
    assert_eq!(table.said("fill.0"), "Mixed, 100%");
    assert_eq!(table.said("size"), "Size 16");
    // One weight for all of it.
    assert!(table.typed("weight", "500"));
    assert_eq!(table.said("weight"), "Medium (500)");
    let runs = table.keys("txt00001");
    assert_eq!(runs["runs"][1]["weight"], Json::Null, "{runs}");
}

#[test]
fn a_hidden_layer_can_still_be_changed() {
    let mut table = Table::new(&[json!({"id": "one00001", "type": "rect", "x": 5, "w": 50,
        "h": 40, "hidden": true, "opacity": 0.5})]);
    table.pick(&["one00001"]);
    assert_eq!(table.said("opacity"), "Opacity 50%");
    assert!(table.typed("opacity", "20"));
    assert_eq!(table.keys("one00001")["opacity"], json!(0.2));
}
