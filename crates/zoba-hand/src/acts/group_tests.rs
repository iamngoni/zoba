//
//  Zoba
//  group_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for putting layers together and taking them apart.

use proptest::prelude::*;
use serde_json::{Value as Json, json};

use super::*;
use crate::{Act, testing::Table};

fn rect(id: &str, [x, y, w, h]: [i32; 4]) -> Json {
    json!({"id": id, "type": "rect", "x": x, "y": y, "w": w, "h": h, "fill": "#17231F"})
}

fn act(table: &mut Table, act: Act) {
    table.hand.act(act);
    table.take_in();
}

fn only(table: &Table) -> String {
    let picked = table.picked();
    assert_eq!(picked.len(), 1, "{picked:?} {:?}", table.refused);
    picked[0].clone()
}

fn screen() -> Table {
    Table::new(&[
        json!({"id": "screen01", "type": "frame", "name": "Home", "w": 400, "h": 300, "children": [
            {"id": "title001", "type": "text", "text": "Rent", "x": 20, "y": 20, "w": 100, "h": 20},
            {"id": "card0001", "type": "frame", "name": "Card", "x": 20, "y": 60, "w": 200, "h": 100, "rotate": 10, "children": [
                rect("dot00001", [10, 10, 20, 20]),
                rect("bar00001", [40, 10, 100, 20]),
            ]},
            rect("foot0001", [0, 280, 400, 20]),
        ]}),
    ])
}

#[test]
fn layers_are_grouped_and_ungrouped() {
    let mut table = screen();
    let before = ["title001", "card0001"].map(|id| table.corners(id));
    table.pick(&["title001", "card0001"]);
    act(&mut table, Act::Group);
    let group = only(&table);
    assert_eq!(table.keys(&group)["type"], "group");
    assert_eq!(table.doc_order("screen01"), [group.as_str(), "foot0001"]);
    assert_eq!(["title001", "card0001"].map(|id| table.corners(id)), before);
    act(&mut table, Act::Ungroup);
    assert_eq!(table.picked(), ["title001", "card0001"]);
    assert_eq!(
        table.doc_order("screen01"),
        ["title001", "card0001", "foot0001"]
    );
    assert_eq!(["title001", "card0001"].map(|id| table.corners(id)), before);
    assert_eq!(table.made[1], "Ungrouped a group");
}

#[test]
fn layers_from_different_places_come_together() {
    let mut table = screen();
    let before = ["title001", "dot00001"].map(|id| table.corners(id));
    table.pick(&["title001", "dot00001"]);
    act(&mut table, Act::Group);
    let group = only(&table);
    assert_eq!(table.parent(&group), "screen01");
    assert_eq!(table.doc_order(&group), ["title001", "dot00001"]);
    assert_eq!(
        table.doc_order("screen01"),
        ["card0001", group.as_str(), "foot0001"],
        "where the topmost of them was seen"
    );
    for (now, was) in ["title001", "dot00001"].iter().zip(before) {
        for (now, was) in table.corners(now).iter().zip(was) {
            assert!((now.0 - was.0).hypot(now.1 - was.1) < 0.01);
        }
    }
    // On the page there may be nothing that all of them are in.
    let mut table = Table::new(&[
        json!({"id": "one00001", "type": "frame", "w": 50, "h": 50, "children": [rect("in000001", [5, 5, 10, 10])]}),
        json!({"id": "two00001", "type": "frame", "x": 100, "w": 50, "h": 50, "children": [rect("in000002", [5, 5, 10, 10])]}),
    ]);
    table.pick(&["in000001", "in000002"]);
    act(&mut table, Act::Frame);
    let frame = only(&table);
    assert_eq!(table.parent(&frame), zoba_doc::testing::PAGE);
    assert_eq!(table.place(&frame), [5.0, 5.0, 110.0, 10.0]);
    assert_eq!(table.at("in000002"), (105.0, 5.0));
}

#[test]
fn a_frame_around_layers_keeps_its_size() {
    let mut table = screen();
    table.pick(&["title001", "foot0001"]);
    act(&mut table, Act::Frame);
    let frame = only(&table);
    let keys = table.keys(&frame);
    assert_eq!((&keys["w"], &keys["h"]), (&json!(400), &json!(280)));
    assert_eq!(table.place(&frame), [0.0, 20.0, 400.0, 280.0]);
}

#[test]
fn parts_of_a_component_stay_together() {
    let mut table = Table::new(&[
        json!({"id": "chip0001", "type": "frame", "name": "Chip", "component": true, "children": [
            rect("part0001", [0, 0, 10, 10]), rect("part0002", [20, 0, 10, 10]),
        ]}),
        json!({"id": "use00001", "type": "use", "of": "chip0001", "x": 100}),
    ]);
    table.pick(&["use00001/part0001", "use00001/part0002"]);
    act(&mut table, Act::Group);
    assert!(
        table.refused[0].contains("part of a component"),
        "{:?}",
        table.refused
    );
    table.pick(&["use00001"]);
    act(&mut table, Act::Ungroup);
    assert!(table.refused[1].contains("detach"), "{:?}", table.refused);
    assert!(table.made.is_empty());
}

#[test]
fn a_layout_is_added_and_taken_away() {
    let mut table = Table::new(&[
        json!({"id": "card0001", "type": "frame", "name": "Card", "w": 200, "h": 100, "children": [
            rect("one00001", [20, 20, 160, 20]), rect("two00001", [20, 50, 160, 20]),
        ]}),
        json!({"id": "group001", "type": "group", "x": 300, "y": 50, "children": [
            rect("in000001", [-20, 0, 20, 20]), rect("in000002", [10, 0, 20, 20]),
        ]}),
        rect("loose001", [0, 300, 40, 40]),
        rect("loose002", [50, 300, 40, 40]),
    ]);
    let ids = [
        "one00001", "two00001", "in000001", "in000002", "loose001", "loose002",
    ];
    let before = ids.map(|id| table.place(id));
    table.pick(&["card0001"]);
    act(&mut table, Act::LayOut);
    assert_eq!(table.keys("card0001")["layout"], "column");
    table.pick(&["group001"]);
    act(&mut table, Act::LayOut);
    let keys = table.keys("group001");
    assert_eq!(
        (&keys["type"], &keys["layout"], &keys["gap"]),
        (&json!("frame"), &json!("row"), &json!(10))
    );
    table.pick(&["loose001", "loose002"]);
    act(&mut table, Act::LayOut);
    let row = only(&table);
    assert_eq!(table.keys(&row)["layout"], "row");
    assert_eq!(ids.map(|id| table.place(id)), before);
    // One by itself gets room around it.
    table.pick(&["loose001"]);
    act(&mut table, Act::LayFree);
    assert!(table.made.len() == 3, "it has no layout");
    table.pick(&[&row, "card0001"]);
    assert!(table.hand.can(Act::LayFree));
    act(&mut table, Act::LayFree);
    assert!(table.keys(&row).get("layout").is_none());
    assert_eq!(ids.map(|id| table.place(id)), before);
    table.pick(&["loose001"]);
    act(&mut table, Act::LayOut);
    let around = only(&table);
    assert_eq!(table.place(&around), [-10.0, 290.0, 60.0, 60.0]);
    assert_eq!(table.place("loose001"), [0.0, 300.0, 40.0, 40.0]);
}

#[test]
fn a_layout_goes_the_way_it_is_told() {
    let mut table = Table::new(&[
        rect("loose001", [0, 0, 40, 40]),
        rect("loose002", [50, 0, 40, 40]),
    ]);
    table.pick(&["loose001", "loose002"]);
    table.hand.lay_out(Some(Axis::Down));
    table.take_in();
    let own = only(&table);
    assert_eq!(table.keys(&own)["layout"], "column");
    table.hand.lay_out(Some(Axis::Across));
    table.take_in();
    assert_eq!(table.keys(&own)["layout"], "row");
}

#[test]
fn shapes_become_one() {
    let mut table = Table::new(&[
        json!({"id": "low00001", "type": "rect", "w": 40, "h": 40, "fill": "#FF0000"}),
        json!({"id": "high0001", "type": "ellipse", "x": 20, "w": 40, "h": 40, "fill": "#00FF00", "stroke": "#000000"}),
    ]);
    table.pick(&["low00001", "high0001"]);
    act(&mut table, Act::Union);
    let shape = only(&table);
    let keys = table.keys(&shape);
    assert_eq!(
        (&keys["combine"], &keys["fill"]),
        (&json!("union"), &json!("#00FF00"))
    );
    assert!(keys.contains_key("stroke"));
    act(&mut table, Act::Exclude);
    assert_eq!(table.keys(&shape)["combine"], "exclude");
    assert_eq!(table.keys(&shape)["fill"], "#00FF00");
    act(&mut table, Act::Ungroup);
    act(&mut table, Act::Subtract);
    let shape = only(&table);
    assert_eq!(table.keys(&shape)["fill"], "#FF0000", "what is cut out of");
    // A plain group gets the paint of what is in it.
    act(&mut table, Act::Ungroup);
    act(&mut table, Act::Group);
    act(&mut table, Act::Intersect);
    let shape = only(&table);
    assert_eq!(table.keys(&shape)["fill"], "#00FF00");
    table.pick(&["low00001"]);
    act(&mut table, Act::Union);
    assert_eq!(
        table.refused,
        ["Select two or more shapes to make one of them"]
    );
}

#[test]
fn a_mask_is_the_lowest_of_them() {
    let mut table = Table::new(&[
        rect("low00001", [0, 0, 40, 40]),
        rect("high0001", [10, 10, 90, 90]),
    ]);
    table.pick(&["low00001", "high0001"]);
    act(&mut table, Act::Mask);
    let group = only(&table);
    assert_eq!(table.keys(&group)["name"], "Masked");
    assert_eq!(table.keys("low00001")["mask"], true);
    table.pick(&["low00001"]);
    assert_eq!(table.hand.title(Act::Mask), "Stop masking");
    act(&mut table, Act::Mask);
    assert!(table.keys("low00001").get("mask").is_none());
}

#[test]
fn components_are_made() {
    let mut table = screen();
    table.pick(&["card0001"]);
    act(&mut table, Act::MakeComponent);
    assert_eq!(table.keys("card0001")["component"], true);
    act(&mut table, Act::MakeComponent);
    assert_eq!(table.refused, ["Card is a component already"]);
    // Something without a name gets one, so that it can be found.
    table.pick(&["title001", "foot0001"]);
    act(&mut table, Act::MakeComponent);
    let own = only(&table);
    assert_eq!(table.keys(&own)["name"], "Component");
    assert_eq!(table.keys(&own)["component"], true);
    table.pick(&["dot00001"]);
    act(&mut table, Act::MakeComponent);
    assert_eq!(table.keys("dot00001")["name"], "Component 2");
}

fn button(id: &str, name: &str, x: i32) -> Json {
    json!({"id": id, "type": "frame", "name": name, "component": true, "x": x, "w": 80, "h": 30, "fill": "#2F9E80"})
}

#[test]
fn components_become_variants() {
    let mut table = Table::new(&[
        button("one00001", "Button/Primary/Usual", 0),
        button("two00001", "Button/Primary/Pressed", 100),
        button("thr00001", "Button/Quiet/Usual", 200),
        json!({"id": "use00001", "type": "use", "of": "two00001", "y": 200}),
    ]);
    table.pick(&["one00001", "two00001", "thr00001"]);
    assert!(table.hand.can(Act::MakeVariants));
    act(&mut table, Act::MakeVariants);
    let set = only(&table);
    let keys = table.keys(&set);
    assert_eq!(keys["name"], "Button");
    assert_eq!(
        keys["variants"],
        json!({"variant": ["Primary", "Quiet"], "state": ["Usual", "Pressed"]})
    );
    assert_eq!(
        table.keys("two00001")["variant"],
        json!({"state": "Pressed", "variant": "Primary"})
    );
    assert_eq!(table.at("one00001"), (0.0, 0.0), "they stay where they are");
    assert_eq!(table.place("use00001"), [0.0, 200.0, 80.0, 30.0]);
    table.doc.check().unwrap();
    // One more starts as a copy of the one that is selected.
    table.pick(&["two00001"]);
    assert!(table.hand.can(Act::AddVariant));
    act(&mut table, Act::AddVariant);
    let more = only(&table);
    assert_eq!(
        table.keys(&more)["variant"],
        json!({"state": "Pressed", "variant": "variant 3"})
    );
    assert_eq!(
        table.keys(&set)["variants"]["variant"],
        json!(["Primary", "Quiet", "variant 3"])
    );
    table.pick(&[&set]);
    act(&mut table, Act::AddVariant);
    assert_eq!(table.doc_order(&set).len(), 5);
    assert!(table.refused.is_empty(), "{:?}", table.refused);
    table.doc.check().unwrap();
}

#[test]
fn a_component_gets_its_first_variant() {
    let mut table = Table::new(&[
        button("one00001", "Button", 50),
        json!({"id": "use00001", "type": "use", "of": "one00001", "y": 200}),
        json!({"id": "text0001", "type": "text", "text": "a", "y": 300}),
    ]);
    table.pick(&["one00001"]);
    act(&mut table, Act::AddVariant);
    let more = only(&table);
    let set = table.parent(&more);
    assert_eq!(table.keys(&set)["name"], "Button");
    assert_eq!(
        table.keys(&set)["variants"],
        json!({"variant": ["default", "variant 2"]})
    );
    assert_eq!(table.at("one00001"), (50.0, 0.0));
    let own = table.place(&more);
    assert!(
        own[0] >= 130.0 || own[1] >= 30.0,
        "beside the first: {own:?}"
    );
    assert_eq!(table.place("use00001"), [0.0, 200.0, 80.0, 30.0]);
    table.pick(&["text0001"]);
    assert!(!table.hand.can(Act::AddVariant));
    let before = table.made.len();
    act(&mut table, Act::AddVariant);
    assert_eq!(table.made.len(), before);
}

#[test]
fn a_set_without_a_layout_makes_room() {
    let mut table = Table::new(&[
        json!({"id": "set00001", "type": "frame", "name": "Chip", "w": 120, "h": 70, "variants": {"tone": ["calm"]}, "children": [
            {"id": "one00001", "type": "frame", "component": true, "variant": {"tone": "calm"}, "x": 20, "y": 20, "w": 80, "h": 30},
        ]}),
    ]);
    table.pick(&["one00001"]);
    act(&mut table, Act::AddVariant);
    let more = only(&table);
    assert_eq!(table.place(&more), [20.0, 70.0, 80.0, 30.0]);
    assert_eq!(table.place("set00001"), [0.0, 0.0, 120.0, 120.0]);
}

#[test]
fn only_components_become_variants() {
    let mut table = Table::new(&[
        button("one00001", "Button", 0),
        rect("rect0001", [100, 0, 10, 10]),
    ]);
    table.pick(&["one00001", "rect0001"]);
    assert!(!table.hand.can(Act::MakeVariants));
    act(&mut table, Act::MakeVariants);
    assert_eq!(table.refused.len(), 1);
}

#[test]
fn names_say_what_sets_variants_apart() {
    let axes = |names: &[&str]| {
        let names: Vec<String> = names.iter().map(|name| (*name).to_owned()).collect();
        axes_of(&names)
    };
    let list = |values: &[&str]| {
        values
            .iter()
            .map(|own| (*own).to_owned())
            .collect::<Vec<_>>()
    };
    assert_eq!(
        axes(&["Size=Large, State=Hover", "Size=Small, State=Hover"]),
        (
            "Component".to_owned(),
            vec![
                ("Size".to_owned(), list(&["Large", "Small"])),
                ("State".to_owned(), list(&["Hover", "Hover"])),
            ]
        )
    );
    assert_eq!(
        axes(&["Card", "Sheet"]),
        (
            "Component".to_owned(),
            vec![("variant".to_owned(), list(&["Card", "Sheet"]))]
        )
    );
    assert_eq!(
        axes(&["UI/Button/A", "UI/Button/B"]),
        (
            "UI/Button".to_owned(),
            vec![("variant".to_owned(), list(&["A", "B"]))]
        )
    );
    assert_eq!(axes(&["a/1/2/3/4", "a/5/6/7/8"]).1[3].0, "property 4");
    // Two with one name are told apart by a number.
    let mut table = Table::new(&[
        button("one00001", "Button", 0),
        button("two00001", "Button", 100),
    ]);
    table.pick(&["one00001", "two00001"]);
    act(&mut table, Act::MakeVariants);
    let set = only(&table);
    assert_eq!(table.keys(&set)["variants"], json!({"variant": ["1", "2"]}));
}

#[test]
fn uses_are_detached_reset_and_swapped() {
    let mut table = Table::new(&[
        json!({"id": "chip0001", "type": "frame", "name": "Chip", "component": true, "w": 40, "h": 20, "fill": "#111111", "children": [
            {"id": "text0001", "type": "text", "name": "Label", "text": "a"},
        ]}),
        json!({"id": "tile0001", "type": "frame", "name": "Tile", "component": true, "y": 50, "w": 90, "h": 90}),
        json!({"id": "use00001", "type": "use", "of": "Chip", "x": 100, "fill": "#222222", "override": {"Label": {"text": "b"}}}),
        json!({"id": "use00002", "type": "use", "of": "Chip", "x": 200, "override": {"Label": {"text": "b"}}}),
        rect("rect0001", [300, 0, 10, 10]),
    ]);
    table.pick(&["use00002/text0001"]);
    assert!(table.hand.can(Act::Reset));
    act(&mut table, Act::Reset);
    assert!(table.keys("use00002").get("override").is_none());
    table.pick(&["use00001", "rect0001"]);
    act(&mut table, Act::Reset);
    assert_eq!(table.keys("use00001"), {
        let mut keys = table.keys("use00002");
        keys.insert("layer".into(), json!("use00001"));
        keys.insert("x".into(), json!(100));
        keys
    });
    table.hand.swap("Tile");
    table.take_in();
    assert_eq!(table.place("use00001"), [100.0, 0.0, 90.0, 90.0]);
    act(&mut table, Act::Detach);
    assert_eq!(table.keys("use00001")["type"], "frame");
    assert_eq!(table.place("use00001"), [100.0, 0.0, 90.0, 90.0]);
    let before = table.made.len();
    for own in [Act::Detach, Act::Reset] {
        assert!(!table.hand.can(own));
        act(&mut table, own);
    }
    table.hand.swap("Tile");
    table.take_in();
    assert_eq!(table.made.len(), before);
}

/// Layers in each other, turned any which way.
fn nested() -> impl Strategy<Value = Vec<(i32, i32, i32, usize)>> {
    prop::collection::vec((0..300_i32, 0..300_i32, 0..360_i32, 0..4_usize), 3..7)
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 80,
        rng_seed: proptest::test_runner::RngSeed::Fixed(24),
        ..ProptestConfig::default()
    })]

    /// Whatever layers are put together, and in what, they stay where they are.
    #[test]
    fn putting_together_moves_nothing(
        layers in nested(),
        picks in prop::collection::btree_set(0..6_usize, 1..5),
        how in 0..5_usize,
    ) {
        let mut inner: Vec<Json> = Vec::new();
        let mut outer: Vec<Json> = Vec::new();
        let mut ids = Vec::new();
        for (at, (x, y, turn, kind)) in layers.iter().enumerate() {
            let id = format!("layer00{at}");
            ids.push(id.clone());
            let flip = [json!(null), json!("x"), json!("y"), json!("xy")][at % 4].clone();
            let mut layer = json!({"id": id, "type": "rect", "x": x, "y": y, "w": 40, "h": 20, "rotate": turn, "flip": flip});
            if *kind == 0 && !inner.is_empty() {
                layer["type"] = json!("frame");
                layer["children"] = json!(std::mem::take(&mut inner));
            }
            if *kind == 1 {
                inner.push(layer);
            } else {
                outer.push(layer);
            }
        }
        outer.extend(inner);
        let mut table = Table::new(&outer);
        let own: Vec<&str> = picks.iter().filter_map(|at| ids.get(*at)).map(String::as_str).collect();
        prop_assume!(!own.is_empty());
        table.pick(&own);
        let before: Vec<_> = ids.iter().map(|id| table.corners(id)).collect();
        let act = [Act::Group, Act::Frame, Act::Mask, Act::Union, Act::MakeComponent][how];
        let can = act != Act::Mask && (act != Act::Union || own.len() > 1);
        table.hand.act(act);
        table.take_in();
        prop_assert!(!can || table.refused.is_empty() || own.len() == 1, "{:?}", table.refused);
        for (id, was) in ids.iter().zip(before) {
            for (is, was) in table.corners(id).iter().zip(was) {
                prop_assert!((is.0 - was.0).hypot(is.1 - was.1) < 0.05, "{id}: {is:?} {was:?}");
            }
        }
        table.doc.check().unwrap();
    }
}
