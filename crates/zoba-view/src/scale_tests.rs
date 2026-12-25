//
//  Zoba
//  scale_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for making layers larger and smaller.

use std::collections::BTreeMap;

use proptest::prelude::*;
use serde_json::json;
use zoba_doc::testing::{PAGE, design, id, map, path};
use zoba_file::testing::config;

use super::*;
use crate::testing::{changed, studio};

fn views() -> Views {
    Views::new(&studio())
}

fn scaled(doc: &Document, layer: &str, by: f64) -> Document {
    changed(doc, |draft| views().scale(draft, &path(layer), by))
}

fn keys(doc: &Document, layer: &str) -> Json {
    let mut keys = doc.layer(id(layer)).unwrap().to_json();
    for key in ["layer", "in", "type", "name"] {
        keys.shift_remove(key);
    }
    Json::Object(keys)
}

/// The boxes of a layer and all in it, on the page.
fn boxes(doc: &Document, layer: &str) -> BTreeMap<String, [f64; 4]> {
    let view = views().of(doc);
    let laid = view.holder(&path(layer)).unwrap();
    let mut all = BTreeMap::new();
    laid.walk(&mut |placed| {
        let rect = placed.bounds();
        all.insert(
            placed.node.path.to_string(),
            [rect.x, rect.y, rect.w, rect.h],
        );
        true
    });
    all
}

#[test]
fn every_length_of_a_layer_changes() {
    let doc = design(&[json!({
        "id": "card0001", "type": "frame", "x": 40, "y": 30, "w": 320, "maxW": 400, "h": "hug",
        "layout": "grid", "columns": ["1fr", 80, "hug"], "gap": [8, 12], "padding": [10, 20],
        "radius": [4, 8, 4, 8], "rotate": 0, "opacity": 0.5, "fill": "#FFFFFF",
        "stroke": {"paint": "#DDDDDD", "width": [0, 0, 1, 0], "dash": [6, 4]},
        "effects": [
            {"effect": "shadow", "x": 1, "y": 4, "blur": 16, "spread": -2, "color": "#00000040"},
            {"effect": "backdrop-blur", "radius": 20},
        ],
        "children": [
            {"id": "text0001", "type": "text", "text": "Rent", "tracking": 0.5, "lineHeight": 1.4},
            {"id": "text0002", "type": "text", "size": 20, "runs": [
                {"text": "$", "raise": 6}, {"text": "450", "size": 32, "tracking": -1},
            ]},
            {"id": "icon0001", "type": "icon", "icon": "house"},
            {"id": "oval0001", "type": "ellipse", "w": 30, "h": "fill", "hole": 0.5, "arc": [0, 90]},
        ],
    })]);
    let doc = scaled(&doc, "card0001", 2.0);
    assert_eq!(
        keys(&doc, "card0001"),
        json!({
            "x": 40, "y": 30, "w": 640, "maxW": 800, "layout": "grid",
            "columns": ["1fr", 160, "hug"], "gap": [16, 24], "padding": [20, 40],
            "fill": "#FFFFFF",
            "stroke": {"paint": "#DDDDDD", "width": [0, 0, 2, 0], "dash": [12, 8]},
            "radius": [8, 16, 8, 16],
            "effects": [
                {"effect": "shadow", "x": 2, "y": 8, "blur": 32, "spread": -4, "color": "#00000040"},
                {"effect": "backdrop-blur", "radius": 40},
            ],
            "opacity": 0.5,
        })
    );
    // What it is when nobody says is said now.
    assert_eq!(
        keys(&doc, "text0001"),
        json!({"text": "Rent", "size": 32, "lineHeight": 1.4, "tracking": 1})
    );
    assert_eq!(
        keys(&doc, "text0002"),
        json!({"runs": [{"text": "$", "raise": 12}, {"text": "450", "size": 64, "tracking": -2}], "size": 40})
    );
    assert_eq!(
        keys(&doc, "icon0001"),
        json!({"w": 48, "h": 48, "icon": "house"})
    );
    assert_eq!(
        keys(&doc, "oval0001"),
        json!({"w": 60, "h": "fill", "arc": [0, 90], "hole": 0.5})
    );
}

#[test]
fn lengths_that_follow_a_variable_become_numbers() {
    let mut draft = Draft::new(&design(&[json!({
        "id": "tight001", "type": "frame", "theme": {"density": "tight"}, "children": [
            {"id": "card0001", "type": "frame", "w": 100, "h": 100, "padding": "$room",
             "fill": "$ink", "children": [
                {"id": "wide0001", "type": "rect", "theme": {"density": "normal"}, "w": "$room", "h": 10},
             ]},
        ],
    })]));
    let axes = json!({"density": ["normal", "tight"]});
    draft.set_axes(&map(&axes)).unwrap();
    let vars = json!({"room": {"normal": 16, "tight": 10}, "ink": "#17231F"});
    draft.set_vars(&map(&vars)).unwrap();
    let doc = scaled(&draft.finish().0, "card0001", 3.0);
    // What it was where it stands, and colours go on following.
    assert_eq!(
        keys(&doc, "card0001"),
        json!({"w": 300, "h": 300, "padding": 30, "fill": "$ink"})
    );
    assert_eq!(keys(&doc, "wide0001")["w"], json!(48));
}

#[test]
fn a_use_stays_a_use() {
    let doc = design(&[
        json!({"id": "button01", "type": "frame", "name": "Button", "component": true,
            "layout": "row", "padding": [10, 20], "fill": "#1E4B3C", "radius": 8,
            "props": {"label": "Label"}, "children": [
                {"id": "label001", "type": "text", "name": "Label", "text": "Pay", "size": 16},
                {"id": "line0001", "type": "rect", "w": 10, "h": 2},
        ]}),
        json!({"id": "use00001", "type": "use", "of": "button01", "x": 300, "y": 40,
            "set": {"label": "Pay rent"}}),
    ]);
    let before = boxes(&doc, "use00001");
    let new = scaled(&doc, "use00001", 2.0);
    assert_eq!(keys(&new, "button01"), keys(&doc, "button01"));
    let own = keys(&new, "use00001");
    assert_eq!(own["of"], json!("button01"));
    assert_eq!(
        (&own["x"], &own["set"]["label"]),
        (&json!(300), &json!("Pay rent"))
    );
    let after = boxes(&new, "use00001");
    let line = after["use00001/line0001"];
    assert_eq!((line[2], line[3]), (20.0, 4.0));
    let height = |boxes: &BTreeMap<String, [f64; 4]>| boxes["use00001"][3];
    assert!((height(&after) - height(&before) * 2.0).abs() <= 1.0);
    // And a part of one, for this use alone.
    let new = scaled(&doc, "use00001/line0001", 5.0);
    assert_eq!(
        boxes(&new, "use00001")["use00001/line0001"][2..],
        [50.0, 10.0]
    );
    assert_eq!(keys(&new, "button01"), keys(&doc, "button01"));
}

/// A mark whose box doesn't start where its layers are placed from.
fn mark() -> Json {
    json!({"id": "mark0001", "type": "group", "x": 100, "y": 50, "children": [
        {"id": "disc0001", "type": "ellipse", "x": 0, "y": 0, "w": 40, "h": 40,
         "stroke": {"paint": "#17231F", "width": 2}},
        {"id": "bar00001", "type": "rect", "x": -10, "y": 10, "w": 60, "h": 5},
        {"id": "turn0001", "type": "rect", "x": 10, "y": 10, "w": 20, "h": 4, "rotate": 90},
    ]})
}

#[test]
fn a_group_keeps_its_corner() {
    let doc = design(&[mark()]);
    assert_eq!(
        boxes(&doc, "mark0001")["mark0001"],
        [90.0, 50.0, 60.0, 40.0]
    );
    let doc = scaled(&doc, "mark0001", 0.5);
    assert_eq!(
        boxes(&doc, "mark0001")["mark0001"],
        [90.0, 50.0, 30.0, 20.0]
    );
    assert_eq!(keys(&doc, "disc0001")["stroke"]["width"], json!(1));
}

#[test]
fn a_stretched_group_leaves_borders_alone() {
    let doc = design(&[mark()]);
    let new = changed(&doc, |draft| {
        views().stretch(draft, &path("mark0001"), (Some(120.0), None))
    });
    assert_eq!(
        boxes(&new, "mark0001")["mark0001"],
        [90.0, 50.0, 120.0, 40.0]
    );
    assert_eq!(keys(&new, "disc0001")["stroke"]["width"], json!(2));
    // Turned on its side, it gets thicker instead of longer.
    let turned = keys(&new, "turn0001");
    assert_eq!((&turned["w"], &turned["h"]), (&json!(20), &json!(8)));
    // The size it has already changes nothing.
    let same = changed(&doc, |draft| {
        views().stretch(draft, &path("mark0001"), (Some(60.0), Some(40.0)))
    });
    assert_eq!(same, doc);
}

#[test]
fn nonsense_is_refused() {
    let doc = design(&[
        mark(),
        json!({"id": "gone0001", "type": "rect", "hidden": true}),
    ]);
    for by in [0.0, -1.0, f64::NAN, f64::INFINITY, 1e9] {
        let error = views().scale(&mut Draft::new(&doc), &path("mark0001"), by);
        assert_eq!(error.unwrap_err().why, Why::Value, "{by}");
    }
    let error = views().scale(&mut Draft::new(&doc), &path("gone0001"), 2.0);
    assert!(error.unwrap_err().what.contains("is hidden"));
}

/// Any of these words.
fn one_of(words: &[&'static str]) -> impl Strategy<Value = &'static str> + use<> {
    prop::sample::select(words.to_vec())
}

/// How big something is, and where it goes in what it is in.
fn stands() -> impl Strategy<Value = JsonMap> {
    let size = || {
        prop_oneof![
            4 => (1..300_i32).prop_map(|size| json!(size)),
            1 => Just(json!("fill")),
            1 => Just(json!("hug")),
        ]
    };
    let pin = (
        one_of(&["left", "center", "right"]),
        one_of(&["top", "middle", "bottom"]),
    );
    let limits = (
        prop::option::weighted(0.1, 5..80_i32),
        prop::option::weighted(0.1, 40..200_i32),
    );
    let place = (-50..200_i32, -50..200_i32, any::<bool>(), 1..3_i32);
    (size(), size(), place, pin, limits).prop_map(|(w, h, (x, y, is_free, span), pin, limits)| {
        let mut keys = map(
            &json!({"x": x, "y": y, "w": w, "h": h, "pin": [pin.0, pin.1],
            "span": [span, 1]}),
        );
        if is_free {
            keys.insert("place".into(), json!("free"));
        }
        if let Some(least) = limits.0 {
            keys.insert("minW".into(), json!(least));
        }
        if let Some(most) = limits.1 {
            keys.insert("maxH".into(), json!(most));
        }
        keys
    })
}

/// Something with a size of its own.
fn leaf() -> impl Strategy<Value = Json> {
    let kind = one_of(&["rect", "ellipse", "polygon", "icon", "note", "web"]);
    (kind, stands()).prop_map(|(kind, mut leaf)| {
        leaf.insert("type".into(), json!(kind));
        if kind == "icon" {
            leaf.insert("icon".into(), json!("house"));
        }
        Json::Object(leaf)
    })
}

/// Frames and groups in each other, with all sorts of layouts.
fn tree() -> impl Strategy<Value = Json> {
    leaf().prop_recursive(3, 24, 5, |inner| {
        let children = prop::collection::vec(inner, 1..5);
        let layout = one_of(&["free", "row", "column", "grid", "group"]);
        let ways = (
            one_of(&["start", "center", "end", "between", "around", "evenly"]),
            one_of(&["start", "center", "end", "stretch"]),
        );
        let room = (0..30_i32, 0..30_i32, 0..90_i32, 10..60_i32);
        (children, layout, ways, room, stands()).prop_map(
            |(children, layout, ways, (gap, padding, rotate, column), mut tree)| {
                tree.insert("children".into(), json!(children));
                // How much room a turned one takes is worked out before it is
                // known how high the others make it.
                if layout == "group" || tree["h"].is_number() {
                    tree.insert("rotate".into(), json!(rotate));
                }
                if layout == "group" {
                    tree.insert("type".into(), json!("group"));
                    tree.retain(|key, _| key != "w" && key != "h");
                    return Json::Object(tree);
                }
                tree.extend(map(
                    &json!({"type": "frame", "layout": layout, "gap": [gap, 5],
                    "padding": padding, "justify": ways.0, "align": ways.1}),
                ));
                if layout == "grid" {
                    tree.insert("columns".into(), json!(["1fr", column, "hug"]));
                }
                Json::Object(tree)
            },
        )
    })
}

/// Every layer in one, with its box in what it is in before it is turned.
fn nodes(doc: &Document, layer: &Path) -> Vec<(String, [f64; 4])> {
    let laid = views().of(doc).holder(layer).unwrap();
    let mut all = Vec::new();
    laid.find(layer).unwrap().node.walk(&mut |node| {
        let zoba_doc::Rect { x, y, w, h } = node.rect;
        all.push((node.path.to_string(), [x, y, w, h]));
    });
    all
}

proptest! {
    #![proptest_config(config(300))]

    #[test]
    fn everything_ends_up_as_many_times_as_large(
        tree in tree(),
        by in 1..40_i32,
        which: prop::sample::Index,
    ) {
        let by = f64::from(by) / 8.0;
        let doc = design(&[json!({"type": "frame", "x": 30, "y": 20, "children": [tree]})]);
        let mut all: Vec<Path> = Vec::new();
        doc.walk_in(id(PAGE), &mut |layer, _| {
            all.push(layer.id.into());
            true
        });
        let layer = which.get(&all);
        let before = nodes(&doc, layer);
        let after = nodes(&changed(&doc, |draft| views().scale(draft, layer, by)), layer);
        prop_assert_eq!(before.len(), after.len());
        for (at, ((name, old), (_, new))) in before.iter().zip(&after).enumerate() {
            // The one that was asked for stays where it is, unless what it is
            // in makes room.
            let skipped = if at == 0 { 2 } else { 0 };
            for (old, new) in old.iter().zip(new).skip(skipped) {
                // Lengths are kept to a thousandth, and there are a few.
                let is_close = (old * by - new).abs() < 0.05;
                prop_assert!(is_close, "{} in {}: {:?} became {:?}", name, layer, old * by, new);
            }
        }
    }
}
