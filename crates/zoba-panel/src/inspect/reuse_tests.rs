//
//  Zoba
//  reuse_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for components: variants, and what each use says for itself.

use serde_json::{Value as Json, json};
use zoba_doc::testing::map;

use crate::{
    inspect::{Did, Shows},
    rows::Mark,
    testing::{Table, lines},
};

/// A row with named parts, a button with variants, and uses of both.
fn table() -> Table {
    let label = |key: &str, layer: &str| json!({"layer": layer, "key": key});
    let row = json!({"id": "row00001", "type": "frame", "component": true, "name": "Money row",
    "layout": "row", "gap": 8, "fill": "#FFFFFF",
    "children": [
        {"id": "ico00001", "type": "icon", "icon": "house", "name": "Mark"},
        {"id": "lab00001", "type": "text", "text": "Label", "name": "Label"},
        {"id": "not00001", "type": "text", "text": "Note", "name": "Small"},
    ],
    "props": {
        "label": label("text", "lab00001"),
        "icon": label("icon", "ico00001"),
        "ground": label("fill", "row00001"),
        "note": label("hidden", "not00001"),
        "corner": label("radius", "row00001"),
    }});
    let button = json!({"id": "btn00001", "type": "frame", "name": "Button", "x": 400,
    "variants": {"state": ["idle", "pressed"], "size": ["small", "large"]},
    "children": [
        {"id": "btn00002", "type": "frame", "component": true, "x": 0, "w": 80, "h": 30,
            "variant": {"state": "idle", "size": "small"}},
        {"id": "btn00003", "type": "frame", "component": true, "x": 100, "w": 80, "h": 30,
            "variant": {"state": "pressed", "size": "small"}},
        {"id": "btn00004", "type": "frame", "component": true, "x": 200, "w": 120, "h": 40,
            "variant": {"state": "idle", "size": "large"}},
    ]});
    let mut table = Table::new(&[
        row,
        button,
        json!({"id": "use00001", "type": "use", "of": "row00001", "y": 100,
            "set": {"label": "Rent"}}),
        json!({"id": "use00002", "type": "use", "of": "row00001", "y": 200,
            "set": {"label": "Water"}}),
        json!({"id": "use00003", "type": "use", "of": "btn00002", "y": 300}),
    ]);
    table.edit(|draft| draft.set_vars(&map(&json!({"ink": "#111111"}))));
    table
}

fn of_section(table: &mut Table, id: &str) -> Vec<String> {
    let mut panel = table.panel();
    panel.sections.retain(|section| section.id == id);
    lines(&panel)
        .iter()
        .map(|line| line.trim().to_owned())
        .collect()
}

#[test]
fn a_use_says_what_its_component_lets_it() {
    let mut table = table();
    table.pick(&["use00001"]);
    let panel = table.panel();
    assert_eq!(panel.of.as_deref(), Some("Money row"));
    assert_eq!(panel.mark, Some(Mark::Use));
    let expected = [
        "Money row",
        "Label Rent",
        "Icon house",
        "Ground #FFFFFF, 100%",
        "Note [x]",
        "Corner 0",
    ];
    assert_eq!(of_section(&mut table, "use"), expected);
    // It comes first in the panel.
    assert_eq!(table.panel().sections[0].id, "use");

    assert!(table.typed("part.label.0", "Rates"));
    assert!(table.typed("part.icon.0", "receipt"));
    assert!(table.typed("part.ground.0", "$ink"));
    assert!(table.answer("part.note.0", &Did::Switched(false)));
    assert!(table.typed("part.corner.0", "12"));
    let keys = table.keys("use00001");
    assert_eq!(
        keys["set"],
        json!({"corner": 12, "ground": "$ink", "icon": "receipt", "label": "Rates", "note": true})
    );
    assert_eq!(keys["override"], Json::Null);
    assert_eq!(table.said("part.note.0"), "Note [ ]");
    // Back to what the component says.
    for (cell, said) in [
        ("part.label.0", "Label Label"),
        ("part.ground.0", "Ground #FFFFFF, 100%"),
    ] {
        assert!(table.cell(cell).links().can_reset);
        assert!(table.answer(cell, &Did::Reset));
        assert_eq!(table.said(cell), said);
        assert!(!table.cell(cell).links().can_reset);
    }
    // The field of the layer itself is the same thing.
    assert!(table.typed("radius", "4"));
    assert_eq!(table.said("part.corner.0"), "Corner 4");
}

#[test]
fn several_uses_of_one_component_change_together() {
    let mut table = table();
    table.pick(&["use00001", "use00002"]);
    assert_eq!(table.panel().of.as_deref(), Some("Money row"));
    assert_eq!(table.said("part.label.0"), "Label Mixed");
    assert_eq!(table.said("part.icon.0"), "Icon house");
    assert!(table.typed("part.icon.0", "star"));
    assert_eq!(table.keys("use00001")["set"]["icon"], "star");
    assert_eq!(table.keys("use00002")["set"]["icon"], "star");
    // Uses of other components have no such section.
    table.pick(&["use00001", "use00003"]);
    assert!(table.panel().section("use").is_none());
    assert_eq!(table.panel().of, None);
}

#[test]
fn a_use_shows_another_variant() {
    let mut table = table();
    table.pick(&["use00003"]);
    assert_eq!(table.panel().of.as_deref(), Some("Button"));
    assert_eq!(
        of_section(&mut table, "use"),
        ["Button", "State [Idle]", "Size [Small]"]
    );
    assert!(table.answer("variant.state", &Did::Chose(1)));
    assert_eq!(table.said("variant.state"), "State [Pressed]");
    assert_eq!(table.said("w"), "W 80");
    // Nobody drew a large one that is pressed, so it takes the nearest.
    assert!(table.answer("variant.size", &Did::Chose(1)));
    assert!(!table.answer("variant.size", &Did::Chose(5)));
    assert!(!table.typed("variant.size", "huge"));
}

#[test]
fn a_layer_of_a_component_becomes_something_to_change() {
    let mut table = table();
    table.pick(&["not00001"]);
    let can_promise = |table: &mut Table, cell: &str| table.cell(cell).links().can_promise;
    assert!(can_promise(&mut table, "text"));
    assert!(table.answer("text", &Did::Promised(" small words ".into())));
    assert_eq!(
        table.made.last().unwrap(),
        "Let each use change small words"
    );
    assert!(!can_promise(&mut table, "text"));
    table.pick(&["use00001"]);
    assert_eq!(table.said("part.small words.0"), "Small words Note");
    // Whole keys can be, and what is inside them can't.
    table.pick(&["not00001"]);
    assert!(can_promise(&mut table, "fill.0"));
    table.add("effects", "Shadow");
    assert!(!can_promise(&mut table, "effects.0.blur"));
    assert!(!table.answer("size", &Did::Promised("  ".into())));
}

#[test]
fn what_uses_can_change_is_renamed_and_taken_back() {
    let mut table = table();
    table.pick(&["row00001"]);
    let expected = [
        "What each use can change",
        "label (Label: words)",
        "icon (Mark: icon)",
        "ground (fill)",
        "note (Small: whether it is shown)",
        "corner (radius)",
    ];
    assert_eq!(of_section(&mut table, "component"), expected);
    assert!(table.typed("props.label", " title "));
    assert_eq!(table.keys("use00001")["set"], json!({"title": "Rent"}));
    assert_eq!(table.keys("use00002")["set"], json!({"title": "Water"}));
    assert!(!table.typed("props.title", "title"));
    assert!(!table.typed("props.title", " "));
    // No two can have the same name.
    assert!(table.typed("props.title", "icon"));
    assert_eq!(table.refused, ["There is a icon already"]);

    assert!(table.answer("props.corner", &Did::Removed));
    assert!(table.panel().cell("props.corner").is_none());
    assert_eq!(table.keys("row00001")["props"]["corner"], Json::Null);
}

#[test]
fn a_component_without_named_parts_says_how_to_get_them() {
    let mut table = Table::new(&[json!({"id": "cmp00001", "type": "frame", "component": true})]);
    table.pick(&["cmp00001"]);
    let own = table.cell("props.note");
    assert_eq!(own.shows, Shows::Note);
    assert!(own.label.starts_with("Right-click a field"));
}

#[test]
fn variants_are_told_apart_by_words() {
    let mut table = table();
    table.pick(&["btn00003"]);
    let expected = ["State pressed", "Size small"];
    assert_eq!(of_section(&mut table, "component")[1..3], expected);
    assert!(table.typed("apart.state", "held"));
    assert_eq!(
        table.keys("btn00003")["variant"],
        json!({"size": "small", "state": "held"})
    );
    let axes = table.keys("btn00001")["variants"].clone();
    assert_eq!(axes["state"], json!(["idle", "pressed", "held"]));
    assert!(!table.typed("apart.state", " "));
}

#[test]
fn every_kind_of_part_has_a_field() {
    let keys = [
        ("w", "W 80"),
        ("opacity", "Opacity 100%"),
        ("gap", "Gap 0"),
        ("padding", "Padding 0"),
        ("clip", "Clip [ ]"),
        ("rotate", "Rotate 0"),
        ("minW", "MinW 0"),
        ("name", "Name"),
        ("shadow", "Shadow"),
    ];
    let mut props = serde_json::Map::new();
    for (key, _) in &keys {
        let own = if *key == "shadow" { "effects" } else { key };
        props.insert((*key).to_owned(), json!({"layer": "cmp00001", "key": own}));
    }
    let words = [
        "size",
        "lineHeight",
        "textAlign",
        "italic",
        "font",
        "weight",
    ];
    for key in words {
        props.insert(key.to_owned(), json!({"layer": "txt00001", "key": key}));
    }
    props.insert("inner".into(), json!({"layer": "use00009", "key": "of"}));
    let mut table = Table::new(&[
        json!({"id": "cmp00002", "type": "frame", "component": true, "name": "Badge", "x": 300,
            "w": 20, "h": 20}),
        json!({"id": "cmp00001", "type": "frame", "component": true, "w": 80, "h": 40,
        "props": props, "children": [
            {"id": "txt00001", "type": "text", "text": "Rent"},
            {"id": "use00009", "type": "use", "of": "cmp00002"},
        ]}),
        json!({"id": "use00001", "type": "use", "of": "cmp00001", "y": 100}),
    ]);
    table.pick(&["use00001"]);
    for (key, said) in keys {
        assert_eq!(table.said(&format!("part.{key}.0")), said);
    }
    assert_eq!(table.said("part.size.0"), "Size 16");
    assert_eq!(table.said("part.textAlign.0"), "TextAlign [To the left]");
    assert_eq!(table.said("part.inner.0"), "Inner Badge");
    // What has no field of its own is typed the way the file has it.
    assert!(table.typed("part.shadow.0", r#"[{"effect":"blur","radius":4}]"#));
    let kept = table.keys("use00001")["set"]["shadow"].clone();
    assert_eq!(kept, json!([{"effect": "blur", "radius": 4}]));
    assert!(!table.typed("part.shadow.0", "soft"));
    assert!(table.typed("part.shadow.0", ""));
    assert_eq!(table.keys("use00001")["set"], Json::Null);
}
