//
//  Zoba
//  flat_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for paths that are made of other layers.

use proptest::{prelude::*, test_runner::RngSeed};
use serde_json::{Value as Json, json};

use crate::{
    Act,
    testing::{Table, difference},
};

/// How much of a picture may be different. Curves are only as exact as Skia
/// is, and it draws letters a little darker than it draws their outlines.
const CLOSE: f64 = 0.001;

fn act(table: &mut Table, act: Act) {
    table.hand.act(act);
    table.take_in();
}

fn only(table: &Table) -> String {
    let picked = table.picked();
    assert_eq!(picked.len(), 1, "{picked:?} {:?}", table.refused);
    picked[0].clone()
}

/// Does something to layers that shouldn't change what one sees.
fn look_the_same(table: &mut Table, pick: &[&str], what: Act) {
    let before = table.pixels(300, 300);
    table.pick(pick);
    act(table, what);
    assert_eq!(table.refused, [""; 0], "{pick:?}");
    let by = difference(&before, &table.pixels(300, 300));
    assert!(by < CLOSE, "{pick:?} differs by {by}");
}

#[test]
fn shapes_become_paths_that_look_the_same() {
    for layer in [
        json!({"type": "rect", "w": 80, "h": 50, "radius": [20, 0, 8, 4], "fill": "#D96C5F", "stroke": {"paint": "#17231F", "width": 4}}),
        json!({"type": "ellipse", "w": 90, "h": 60, "hole": 0.5, "fill": "#D96C5F", "rotate": 30}),
        json!({"type": "ellipse", "w": 90, "h": 60, "arc": [20, 250], "fill": "#D96C5F", "flip": "x"}),
        json!({"type": "polygon", "sides": 5, "radius": 6, "w": 80, "h": 80, "fill": "#D96C5F", "rotate": -20, "flip": "y"}),
        json!({"type": "path", "box": [0, 0, 24, 24], "d": "M4 4H20V20H4Z M8 8H16V16H8Z", "rule": "evenodd", "w": 96, "h": 48, "fill": "#D96C5F"}),
        json!({"type": "text", "text": "Rent & food", "size": 40, "weight": 700, "rotate": 12}),
        json!({"type": "text", "text": "Rent", "size": 40, "fill": "#D96C5F"}),
        json!({"type": "icon", "icon": "house", "pack": "lucide", "w": 80, "h": 80, "rotate": 45}),
        json!({"type": "frame", "w": 80, "h": 50, "radius": 12, "fill": "#D96C5F"}),
    ] {
        let mut layer = layer;
        for (key, value) in [
            ("id", json!("shape001")),
            ("name", json!("Shape")),
            ("x", json!(60)),
            ("y", json!(70)),
        ] {
            layer[key] = value;
        }
        let mut table = Table::new(&[layer.clone()]);
        look_the_same(&mut table, &["shape001"], Act::Flatten);
        let keys = table.keys("shape001");
        assert_eq!(keys["type"], "path", "{layer}");
        assert_eq!(keys["name"], "Shape");
        assert_eq!(table.made, ["Flattened Shape"]);
        assert_eq!(table.picked(), ["shape001"]);
        for key in [
            "radius", "hole", "arc", "sides", "box", "text", "size", "icon",
        ] {
            assert!(!keys.contains_key(key), "{key} of {layer}");
        }
        // There is nothing left to do.
        act(&mut table, Act::Flatten);
        assert_eq!(table.made.len(), 1, "{keys:?}");
    }
}

#[test]
fn several_layers_become_one_path() {
    let layers = [
        json!({"id": "screen01", "type": "frame", "x": 10, "y": 10, "w": 280, "h": 280, "children": [
            {"id": "card0001", "type": "frame", "x": 20, "y": 20, "w": 200, "h": 100, "rotate": 10, "children": [
                {"id": "dot00001", "type": "ellipse", "x": 10, "y": 10, "w": 60, "h": 60, "fill": "#17231F"},
            ]},
            {"id": "bar00001", "type": "rect", "x": 60, "y": 50, "w": 120, "h": 20, "rotate": -30, "fill": "#17231F"},
            {"id": "word0001", "type": "text", "text": "Rent", "x": 100, "y": 100, "size": 60, "fill": "#17231F",
             "effects": [{"effect": "shadow", "y": 4, "blur": 0, "color": "#00000040"}]},
            {"id": "over0001", "type": "rect", "x": 200, "y": 200, "w": 20, "h": 20, "fill": "#FFFFFF"},
        ]}),
    ];
    let mut table = Table::new(&layers);
    // The shadow is that of all of them, so it is looked at without.
    table.edit(|draft| {
        draft.update(
            &"word0001".parse().unwrap(),
            json!({"effects": null}).as_object().unwrap(),
        )
    });
    look_the_same(
        &mut table,
        &["dot00001", "bar00001", "word0001"],
        Act::Flatten,
    );
    let path = only(&table);
    let keys = table.keys(&path);
    assert_eq!(
        (&keys["type"], &keys["fill"]),
        (&json!("path"), &json!("#17231F"))
    );
    assert_eq!(
        table.doc_order("screen01"),
        ["card0001", path.as_str(), "over0001"]
    );
    assert_eq!(table.doc_order("card0001"), [""; 0]);
    assert_eq!(table.made, ["Flattened 3 layers"]);

    let mut table = Table::new(&layers);
    table.pick(&["dot00001", "word0001"]);
    act(&mut table, Act::Flatten);
    assert_eq!(table.keys(&only(&table))["effects"][0]["effect"], "shadow");
}

#[test]
fn a_group_becomes_a_path_with_its_name() {
    let mut table = Table::new(&[
        json!({"id": "logo0001", "type": "group", "name": "Logo", "x": 40, "y": 50, "rotate": 25, "opacity": 0.5, "children": [
            {"id": "one00001", "type": "rect", "x": -10, "y": -10, "w": 60, "h": 20, "fill": "#17231F"},
            {"id": "two00001", "type": "group", "x": 30, "y": 30, "flip": "x", "children": [
                {"id": "in000001", "type": "polygon", "sides": 3, "x": 5, "y": 5, "w": 60, "h": 60, "fill": "#17231F"},
                {"id": "in000002", "type": "group", "combine": "subtract", "fill": "#17231F", "x": 70, "children": [
                    {"id": "in000003", "type": "ellipse", "w": 60, "h": 60},
                    {"id": "in000004", "type": "ellipse", "x": 15, "y": 15, "w": 30, "h": 30},
                ]},
            ]},
        ]}),
    ]);
    look_the_same(&mut table, &["logo0001"], Act::Flatten);
    let keys = table.keys("logo0001");
    assert_eq!(
        (&keys["type"], &keys["name"]),
        (&json!("path"), &json!("Logo"))
    );
    assert_eq!(
        (&keys["rotate"], &keys["opacity"]),
        (&json!(25), &json!(0.5))
    );
    assert_eq!(table.doc.layer_count(), 1);

    // A group that is one shape already keeps the look it has.
    let mut table = Table::new(&[
        json!({"id": "ring0001", "type": "group", "combine": "subtract", "x": 40, "y": 50, "fill": "$ink", "children": [
            {"id": "one00001", "type": "ellipse", "w": 60, "h": 60},
            {"id": "two00001", "type": "ellipse", "x": 15, "y": 15, "w": 30, "h": 30},
        ]}),
    ]);
    look_the_same(&mut table, &["ring0001"], Act::Flatten);
    assert_eq!(table.keys("ring0001")["fill"], "$ink");
}

#[test]
fn lines_stay_lines() {
    let mut table = Table::new(&[
        json!({"id": "one00001", "type": "path", "d": "M0 0L60 40", "x": 20, "y": 20, "stroke": {"paint": "#17231F", "width": 6, "align": "center", "cap": "round"}}),
        json!({"id": "two00001", "type": "path", "d": "M0 40C20 0 40 0 60 40", "x": 50, "y": 20, "stroke": {"paint": "#17231F", "width": 6, "align": "center", "cap": "round"}}),
    ]);
    look_the_same(&mut table, &["one00001", "two00001"], Act::Flatten);
    let keys = table.keys(&only(&table));
    assert_eq!(keys["stroke"]["width"], 6);
    assert_eq!(keys["d"].as_str().unwrap().matches('M').count(), 2);
    assert!(!keys.contains_key("fill"));
}

#[test]
fn lines_over_shapes_become_a_part_of_them() {
    let mut table = Table::new(&[
        json!({"id": "dot00001", "type": "ellipse", "x": 40, "y": 40, "w": 60, "h": 60, "fill": "#17231F"}),
        json!({"id": "line0001", "type": "path", "d": "M0 0L120 80", "x": 60, "y": 60, "stroke": [{"paint": "#17231F", "width": 8, "align": "center"}]}),
    ]);
    look_the_same(&mut table, &["dot00001", "line0001"], Act::Flatten);
    let keys = table.keys(&only(&table));
    assert_eq!(keys["fill"], "#17231F");
    assert!(!keys.contains_key("stroke"));
}

#[test]
fn what_isnt_a_shape_says_so() {
    let mut table = Table::new(&[
        json!({"id": "card0001", "type": "frame", "name": "Card", "component": true, "w": 50, "h": 50, "children": [
            {"id": "part0001", "type": "rect", "name": "Part", "w": 10, "h": 10},
        ]}),
        json!({"id": "use00001", "type": "use", "of": "card0001", "x": 100}),
        json!({"id": "note0001", "type": "note", "text": "Later", "x": 200}),
        json!({"id": "group001", "type": "group", "children": [
            {"id": "mask0001", "type": "ellipse", "name": "Hole", "mask": true, "w": 10, "h": 10, "fill": "#000000"},
            {"id": "rect0001", "type": "rect", "w": 10, "h": 10, "fill": "#000000"},
        ]}),
        json!({"id": "text0001", "type": "text", "name": "Nothing", "text": " ", "y": 200}),
    ]);
    for (own, why) in [
        (
            "card0001",
            "Card can't be a path. Only shapes, words and icons can",
        ),
        ("use00001", "Card can't be a path"),
        ("note0001", "can't be a path"),
        ("group001", "Hole is a mask, and a path can't have one"),
        ("use00001/part0001", "Part is part of a component"),
        ("text0001", "There is nothing to see in"),
    ] {
        table.refused.clear();
        table.pick(&[own]);
        act(&mut table, Act::Flatten);
        assert!(table.refused[0].contains(why), "{:?}", table.refused);
        assert_eq!(table.made, [""; 0]);
    }
    table.refused.clear();
    table.pick(&["rect0001"]);
    act(&mut table, Act::OutlineBorder);
    assert_eq!(table.refused, ["Select layers that have a border"]);
    table.pick(&[]);
    act(&mut table, Act::Flatten);
    assert!(!table.hand.can(Act::Flatten) && !table.hand.can(Act::OutlineBorder));
}

#[test]
fn a_border_becomes_a_shape() {
    let mut table = Table::new(&[
        json!({"id": "line0001", "type": "path", "name": "Line", "d": "M0 40C20 0 40 0 60 40", "x": 50, "y": 20, "rotate": 40,
               "stroke": {"paint": "$ink", "width": 6, "align": "center", "cap": "round", "dash": [10, 12]}}),
        json!({"id": "box00001", "type": "rect", "x": 50, "y": 120, "w": 90, "h": 60, "radius": 12, "stroke": {"paint": "#D96C5F", "width": 6}}),
        json!({"id": "word0001", "type": "text", "text": "Rent", "size": 60, "x": 50, "y": 200, "fill": [], "stroke": {"paint": "#D96C5F", "width": 2, "align": "outside"}}),
    ]);
    for own in ["line0001", "box00001", "word0001"] {
        look_the_same(&mut table, &[own], Act::OutlineBorder);
        assert_eq!(table.picked(), [own]);
        let keys = table.keys(own);
        assert_eq!(keys["type"], "path");
        assert!(!keys.contains_key("stroke"), "{keys:?}");
    }
    assert_eq!(table.keys("line0001")["fill"], "$ink");
    assert_eq!(table.made[0], "Outlined the border of Line");
}

#[test]
fn a_border_around_a_fill_becomes_a_layer_over_it() {
    let mut table = Table::new(&[
        json!({"id": "row00001", "type": "frame", "layout": "row", "gap": 10, "padding": 20, "children": [
            {"id": "one00001", "type": "rect", "w": 40, "h": 40, "fill": "#17231F"},
            {"id": "two00001", "type": "ellipse", "name": "Dot", "w": 80, "h": 60, "rotate": 20, "opacity": 0.5, "fill": "#17231F",
             "stroke": [{"paint": "#D96C5F", "width": 6}, {"paint": "#3E9F63", "width": 2, "align": "outside"}, {"paint": "#3E9F63", "width": 0}]},
            {"id": "tre00001", "type": "rect", "w": 40, "h": 40, "fill": "#17231F"},
        ]}),
    ]);
    // Half see-through, the border would show the fill below it.
    table.edit(|draft| {
        draft.update(
            &"two00001".parse().unwrap(),
            json!({"opacity": null}).as_object().unwrap(),
        )
    });
    look_the_same(&mut table, &["two00001"], Act::OutlineBorder);
    let made = table.picked();
    assert_eq!(made.len(), 2, "a border without a width shows nothing");
    assert_eq!(
        table.doc_order("row00001"),
        ["one00001", "two00001", &made[0], &made[1], "tre00001"]
    );
    let keys = table.keys(&made[0]);
    assert_eq!(
        (&keys["name"], &keys["fill"]),
        (&json!("Dot border"), &json!("#D96C5F"))
    );
    assert_eq!(
        (&keys["place"], &keys["rotate"]),
        (&json!("free"), &json!(20))
    );
    assert!(!table.keys("two00001").contains_key("stroke"));
}

fn shape() -> impl Strategy<Value = Json> {
    let kinds = prop_oneof![
        Just(json!({"type": "rect", "radius": 9})),
        Just(json!({"type": "ellipse"})),
        Just(json!({"type": "ellipse", "hole": 0.4})),
        Just(json!({"type": "polygon", "sides": 6})),
        Just(json!({"type": "path", "d": "M0 20C0 0 30 0 30 20L15 40Z"})),
    ];
    let place = (0..120_i32, 0..120_i32, 20..90_i32, 20..90_i32);
    let flips = prop::sample::select(vec!["none", "x", "y", "xy"]);
    (kinds, place, 0..360_i32, flips).prop_map(|(mut layer, (x, y, w, h), rotate, flip)| {
        for (key, value) in [("x", x), ("y", y), ("w", w), ("h", h), ("rotate", rotate)] {
            layer[key] = json!(value);
        }
        layer["flip"] = json!(flip);
        layer["fill"] = json!("#17231F");
        layer
    })
}

proptest! {
    #![proptest_config(ProptestConfig {
        rng_seed: RngSeed::Fixed(24),
        cases: 60,
        ..ProptestConfig::default()
    })]

    #[test]
    fn nothing_looks_different_when_it_is_flat(
        mut layers in prop::collection::vec(shape(), 1..5),
        holder in prop::sample::select(vec!["frame", "group"]),
        turn in 0..360_i32,
        by_group in any::<bool>(),
    ) {
        for (at, layer) in layers.iter_mut().enumerate() {
            layer["id"] = json!(format!("shape00{at}"));
        }
        let picked: Vec<String> = (0..layers.len()).map(|at| format!("shape00{at}")).collect();
        let mut holds = json!({"id": "holder01", "type": holder, "x": 60, "y": 60, "rotate": turn, "children": layers});
        if holder == "frame" {
            (holds["w"], holds["h"]) = (json!(180), json!(180));
        }
        let mut table = Table::new(&[holds]);
        let picked: Vec<&str> = picked.iter().map(String::as_str).collect();
        if by_group && holder == "group" {
            look_the_same(&mut table, &["holder01"], Act::Flatten);
        } else {
            look_the_same(&mut table, &picked, Act::Flatten);
        }
        let own = only(&table);
        prop_assert_eq!(&table.keys(&own)["type"], "path");
    }
}
