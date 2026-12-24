//
//  Zoba
//  place_tests.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use std::fmt::Write as _;

use proptest::{collection::vec, prelude::*};
use serde_json::{Value as Json, json};
use zoba_doc::{
    Document, Resolver, Scope, Sides,
    testing::{design, id},
};
use zoba_file::Theme;

use super::*;
use crate::testing::Plain;

fn resolved(json: &Json) -> Node {
    let mut json = json.clone();
    json["id"] = json!("t0p00000");
    let doc = design(&[json]);
    Resolver::new(&doc)
        .resolve(id("t0p00000"))
        .expect("a layer to place")
}

pub(crate) fn placed(json: &Json) -> Node {
    let mut node = resolved(json);
    place(&mut node, &mut Plain::default());
    node
}

/// Every named layer with its box: `Name x,y wxh`.
fn boxes(json: &Json) -> String {
    fn write(node: &Node, out: &mut String) {
        let Rect { x, y, w, h } = node.rect;
        let round = |side: f64| (side * 100.0).round() / 100.0 + 0.0;
        write!(
            out,
            "{}{} {},{} {}x{}",
            if out.is_empty() { "" } else { "; " },
            node.name,
            round(x),
            round(y),
            round(w),
            round(h)
        )
        .expect("a string takes text");
        for child in &node.children {
            write(child, out);
        }
    }
    let mut out = String::new();
    write(&placed(json), &mut out);
    out
}

#[test]
fn a_row_hugs_and_shares() {
    assert_eq!(
        boxes(
            &json!({"type": "row", "name": "R", "x": 7, "y": 9, "gap": 10, "padding": [4, 8], "children": [{"name": "a", "w": 20, "h": 30}, {"name": "b", "w": 40, "h": 10}]})
        ),
        "R 7,9 86x38; a 8,4 20x30; b 38,4 40x10"
    );
    assert_eq!(
        boxes(
            &json!({"type": "row", "name": "R", "w": 200, "gap": 10, "children": [{"name": "a", "w": 20, "h": 30}, {"name": "b", "w": "fill", "h": "fill"}, {"name": "c", "w": "fill", "maxW": 40, "h": 8}]})
        ),
        "R 0,0 200x30; a 0,0 20x30; b 30,0 120x30; c 160,0 40x8"
    );
    assert_eq!(
        boxes(
            &json!({"type": "row", "name": "R", "gap": 10, "children": [{"name": "a", "w": 20, "h": 30}, {"name": "b", "w": "fill", "h": 5}]})
        ),
        "R 0,0 30x30; a 0,0 20x30; b 30,0 0x5",
        "one that fills doesn't count towards a parent that hugs"
    );
}

#[test]
fn a_column_hugs_and_shares() {
    assert_eq!(
        boxes(
            &json!({"type": "column", "name": "C", "h": 100, "gap": 5, "padding": 10, "children": [{"name": "a", "w": 20, "h": 30}, {"name": "b", "w": "fill", "h": "fill"}, {"name": "c", "w": 60, "h": "fill", "minH": 25}]})
        ),
        "C 0,0 80x100; a 10,10 20x30; b 10,45 60x15; c 10,65 60x25"
    );
}

#[test]
fn lines_children_up() {
    let row = |keys: Json| {
        let mut row = json!({"type": "row", "name": "R", "w": 100, "h": 50, "children": [{"name": "a", "w": 20, "h": 10}, {"name": "b", "w": 20, "h": 30}]});
        row.as_object_mut()
            .expect("an object")
            .extend(keys.as_object().expect("an object").clone());
        boxes(&row).trim_start_matches("R 0,0 100x50; ").to_owned()
    };
    assert_eq!(
        row(json!({"justify": "center", "align": "center"})),
        "a 30,20 20x10; b 50,10 20x30"
    );
    assert_eq!(
        row(json!({"justify": "end", "align": "end", "gap": 4})),
        "a 56,40 20x10; b 80,20 20x30"
    );
    assert_eq!(
        row(json!({"justify": "between"})),
        "a 0,0 20x10; b 80,0 20x30"
    );
    assert_eq!(
        row(json!({"justify": "around"})),
        "a 15,0 20x10; b 65,0 20x30"
    );
    assert_eq!(
        row(json!({"justify": "evenly"})),
        "a 20,0 20x10; b 60,0 20x30"
    );
    assert_eq!(
        row(json!({"w": 30, "justify": "between"})),
        "R 0,0 30x50; a 0,0 20x10; b 10,0 20x30",
        "they overlap when there is no room and no gap"
    );
}

#[test]
fn stretching_only_changes_layers_that_hug() {
    assert_eq!(
        boxes(
            &json!({"type": "row", "name": "R", "h": 50, "align": "stretch", "children": [{"type": "frame", "name": "a", "w": 20}, {"name": "b", "w": 20, "h": 30}, {"type": "frame", "name": "c", "w": 20, "rotate": 90}]})
        ),
        "R 0,0 40x50; a 0,0 20x50; b 20,0 20x30; c 30,10 20x0",
        "a turned one keeps its size"
    );
    assert_eq!(
        boxes(
            &json!({"type": "column", "name": "C", "w": 60, "align": "stretch", "children": [{"type": "text", "name": "t", "size": 10, "text": "one two three"}]})
        ),
        "C 0,0 60x25; t 0,0 60x25",
        "text wraps in the width it is given"
    );
}

#[test]
fn text_wraps_only_when_it_has_to() {
    assert_eq!(
        boxes(&json!({"type": "text", "name": "t", "size": 10, "text": "one two three"})),
        "t 0,0 65x12.5"
    );
    assert_eq!(
        boxes(&json!({"type": "text", "name": "t", "size": 10, "w": 40, "text": "one two three"})),
        "t 0,0 40x25"
    );
    assert_eq!(
        boxes(
            &json!({"type": "text", "name": "t", "size": 10, "maxW": 40, "text": "one two three"})
        ),
        "t 0,0 40x25"
    );
    assert_eq!(
        boxes(
            &json!({"type": "text", "name": "t", "size": 10, "w": 40, "lines": 1, "text": "one two three"})
        ),
        "t 0,0 40x12.5"
    );
    assert_eq!(
        boxes(&json!({"type": "note", "name": "n", "text": "hi"})),
        "n 0,0 240x52.3"
    );
}

#[test]
fn rows_wrap_onto_new_lines() {
    let chips: Vec<Json> = (0..5)
        .map(|at| json!({"name": format!("{at}"), "w": 40, "h": if at == 1 { 20 } else { 10 }}))
        .collect();
    assert_eq!(
        boxes(
            &json!({"type": "row", "name": "R", "w": 100, "wrap": true, "gap": [6, 10], "align": "center", "children": chips})
        ),
        "R 0,0 100x52; 0 0,5 40x10; 1 50,0 40x20; 2 0,26 40x10; 3 50,26 40x10; 4 0,42 40x10"
    );
    assert_eq!(
        boxes(
            &json!({"type": "row", "name": "R", "maxW": 100, "wrap": true, "children": [{"name": "a", "w": 60, "h": 10}, {"name": "b", "w": 60, "h": 10}]})
        ),
        "R 0,0 100x20; a 0,0 60x10; b 0,10 60x10"
    );
    assert_eq!(
        boxes(
            &json!({"type": "row", "name": "R", "w": 100, "wrap": true, "children": [{"name": "a", "w": 60, "h": 10}, {"name": "b", "w": "fill", "minW": 50, "h": "fill", "minH": 5}, {"name": "c", "w": 30, "h": 8}]})
        ),
        "R 0,0 100x18; a 0,0 60x10; b 0,10 70x8; c 70,10 30x8",
        "one that fills moves to the next line when its least doesn't fit"
    );
}

#[test]
fn grids_place_layers_in_cells() {
    let cell = |name: &str, keys: Json| {
        let mut cell = json!({"name": name, "w": "fill", "h": 20});
        cell.as_object_mut()
            .expect("an object")
            .extend(keys.as_object().expect("an object").clone());
        cell
    };
    assert_eq!(
        boxes(
            &json!({"type": "grid", "name": "G", "w": 110, "columns": 2, "gap": 10, "padding": 5, "children": [cell("a", json!({})), cell("b", json!({"h": 30})), cell("c", json!({"span": [2, 1]})), cell("d", json!({"w": 10, "place": "free", "x": 1, "y": 2}))]})
        ),
        "G 0,0 110x70; a 5,5 45x20; b 60,5 45x30; c 5,45 100x20; d 1,2 10x20"
    );
    assert_eq!(
        boxes(
            &json!({"type": "grid", "name": "G", "columns": ["hug", 30], "justify": "end", "align": "center", "children": [cell("a", json!({"w": 10})), cell("b", json!({"w": 10, "h": 40})), cell("c", json!({"w": 50}))]})
        ),
        "G 0,0 80x60; a 40,10 10x20; b 70,0 10x40; c 0,40 50x20"
    );
    assert_eq!(
        boxes(
            &json!({"type": "grid", "name": "G", "w": 100, "h": 100, "columns": 1, "justify": "center", "align": "stretch", "children": [cell("a", json!({"w": 10})), cell("b", json!({"h": "fill"})), {"type": "frame", "name": "c", "w": 20, "minH": 5}]})
        ),
        "G 0,0 100x100; a 45,0 10x20; b 0,20 100x75; c 40,95 20x5"
    );
}

#[test]
fn free_layers_are_measured_from_their_pins() {
    let at = |pin: &str| {
        boxes(&json!({"type": "frame", "name": "F", "w": 100, "h": 80, "padding": 9, "layout": "row", "children": [{"name": "a", "place": "free", "w": 20, "h": 10, "x": 5, "y": 6, "pin": pin}]})).trim_start_matches("F 0,0 100x80; ").to_owned()
    };
    assert_eq!(at("top-left"), "a 5,6 20x10");
    assert_eq!(at("bottom-right"), "a 75,64 20x10");
    assert_eq!(at("center"), "a 45,41 20x10");
    assert_eq!(
        boxes(
            &json!({"type": "frame", "name": "F", "w": 100, "h": 80, "children": [{"name": "a", "w": "fill", "h": "fill", "x": 5, "y": 6}]})
        ),
        "F 0,0 100x80; a 5,6 90x68",
        "filling leaves the same margin on both sides"
    );
}

#[test]
fn a_free_frame_hugs_what_is_in_it() {
    assert_eq!(
        boxes(
            &json!({"type": "frame", "name": "F", "children": [{"name": "a", "x": 10, "y": 5, "w": 20, "h": 10}, {"name": "b", "w": "fill", "h": 40}]})
        ),
        "F 0,0 30x40; a 10,5 20x10; b 0,0 30x40"
    );
    assert_eq!(
        boxes(
            &json!({"type": "frame", "name": "F", "children": [{"name": "a", "x": 10, "y": 5, "w": 20, "h": 10, "pin": "bottom-right"}, {"name": "b", "x": -4, "y": 2, "w": 30, "h": 6, "pin": "center"}]})
        ),
        "F 0,0 38x15; a 8,0 20x10; b 0,6.5 30x6"
    );
    assert_eq!(boxes(&json!({"type": "frame", "name": "F"})), "F 0,0 0x0");
}

#[test]
fn groups_are_as_big_as_what_is_in_them() {
    let group = json!({"type": "group", "name": "G", "x": 100, "y": 100, "children": [{"name": "a", "x": -10, "y": 5, "w": 20, "h": 10}, {"name": "b", "x": 10, "y": 20, "w": 5, "h": 5}]});
    let node = placed(&group);
    assert_eq!(
        (node.rect, node.origin),
        (Rect::new(90.0, 105.0, 25.0, 20.0), (10.0, -5.0))
    );
    assert_eq!(
        node.children[0].rect,
        Rect::new(-10.0, 5.0, 20.0, 10.0),
        "what is in it is measured from the group's own x and y"
    );
    assert_eq!(
        boxes(
            &json!({"type": "row", "name": "R", "gap": 5, "align": "stretch", "children": [group, {"name": "c", "w": 10, "h": 30}]})
        ),
        "R 0,0 40x30; G 0,0 25x20; a -10,5 20x10; b 10,20 5x5; c 30,0 10x30"
    );
    assert_eq!(
        boxes(&json!({"type": "group", "name": "G", "x": 3})),
        "G 3,0 0x0"
    );
    assert_eq!(
        boxes(
            &json!({"type": "row", "name": "R", "children": [{"type": "group", "name": "G", "rotate": 90, "children": [{"name": "a", "w": 40, "h": 10}]}]})
        ),
        "R 0,0 10x40; G -15,15 40x10; a 0,0 40x10"
    );
}

#[test]
fn turned_layers_take_the_space_of_their_turned_box() {
    assert_eq!(
        boxes(
            &json!({"type": "row", "name": "R", "children": [{"name": "a", "w": 40, "h": 10, "rotate": 90}, {"name": "b", "w": 5, "h": 5}]})
        ),
        "R 0,0 15x40; a -15,15 40x10; b 10,0 5x5"
    );
    assert_eq!(
        boxes(
            &json!({"type": "column", "name": "C", "children": [{"type": "text", "name": "t", "size": 10, "text": "four", "rotate": 90}, {"name": "b", "w": 5, "h": 5}]})
        ),
        "C 0,0 12.5x25; t -3.75,3.75 20x12.5; b 0,20 5x5"
    );
    assert_eq!(
        boxes(
            &json!({"type": "frame", "name": "F", "children": [{"name": "a", "w": 40, "h": 10, "rotate": 90}]})
        ),
        "F 0,0 25x25; a 0,0 40x10",
        "x and y are for the box before it is turned"
    );
    assert_eq!(
        boxes(
            &json!({"type": "row", "name": "R", "children": [{"name": "a", "w": 40, "h": 10, "rotate": 180}]})
        ),
        "R 0,0 40x10; a 0,0 40x10"
    );
}

#[test]
fn text_lines_up_on_its_baseline() {
    let text = |name: &str, size: u32, words: &str| json!({"type": "text", "name": name, "size": size, "text": words});
    assert_eq!(
        boxes(
            &json!({"type": "row", "name": "R", "align": "baseline", "children": [text("big", 40, "A"), text("small", 10, "a"), {"name": "box", "w": 8, "h": 8}]})
        ),
        "R 0,0 33x50; big 0,0 20x50; small 20,30 5x12.5; box 25,32 8x8"
    );
    assert_eq!(
        boxes(
            &json!({"type": "row", "name": "R", "align": "baseline", "children": [text("big", 40, "A"), {"type": "column", "name": "in", "padding": 10, "children": [text("small", 10, "a")]}, {"name": "f", "w": 3, "h": "fill"}]})
        ),
        "R 0,0 48x52.5; big 0,0 20x50; in 20,20 25x32.5; small 10,10 5x12.5; f 45,0 3x52.5",
        "a frame lines up by the first text in it"
    );
    let low = json!({"type": "text", "name": "low", "size": 10, "text": "a", "h": 20, "vAlign": "bottom"});
    let middle = json!({"type": "text", "name": "mid", "size": 10, "text": "a", "h": 20, "vAlign": "middle"});
    assert_eq!(
        boxes(&json!({"type": "row", "name": "R", "align": "baseline", "children": [low, middle]})),
        "R 0,0 10x23.75; low 0,0 5x20; mid 5,3.75 5x20"
    );
}

#[test]
fn shapes_have_sizes_of_their_own() {
    assert_eq!(
        boxes(&json!({"type": "icon", "name": "i", "icon": "house"})),
        "i 0,0 24x24"
    );
    assert_eq!(
        boxes(&json!({"type": "icon", "name": "i", "icon": "house", "w": 16})),
        "i 0,0 16x16"
    );
    assert_eq!(
        boxes(&json!({"type": "path", "name": "p", "d": "0 0 30 10"})),
        "p 0,0 30x10"
    );
    assert_eq!(
        boxes(&json!({"type": "path", "name": "p", "d": "0 0 30 10", "w": 60})),
        "p 0,0 60x20"
    );
    assert_eq!(
        boxes(&json!({"type": "path", "name": "p", "d": "", "w": 60})),
        "p 0,0 60x0"
    );
    assert_eq!(
        boxes(&json!({"type": "path", "name": "p", "d": "", "box": [0, 0, 24, 12]})),
        "p 0,0 24x12"
    );
    assert_eq!(
        boxes(&json!({"type": "web", "name": "w", "device": "phone"})),
        "w 0,0 402x874"
    );
    assert_eq!(
        boxes(&json!({"type": "web", "name": "w"})),
        "w 0,0 1440x900"
    );
    assert_eq!(
        boxes(&json!({"type": "web", "name": "w", "device": "tablet"})),
        "w 0,0 834x1194"
    );
    assert_eq!(
        boxes(&json!({"type": "web", "name": "w", "device": "tablet-landscape"})),
        "w 0,0 1194x834"
    );
    assert_eq!(
        boxes(&json!({"type": "web", "name": "w", "device": "phone-landscape"})),
        "w 0,0 874x402"
    );
    assert_eq!(boxes(&json!({"type": "ellipse", "name": "e"})), "e 0,0 0x0");
    let mut missing = Node::new(
        "m1ss1ng1".parse().expect("a path"),
        "m",
        Shape::Missing("gone".into()),
    );
    place(&mut missing, &mut Plain::default());
    assert_eq!((missing.rect.w, missing.rect.h), MISSING);
}

#[test]
fn pictures_keep_their_shape() {
    let picture = |w: Sizing, h: Sizing, crop: [f32; 4]| {
        let mut asset = zoba_file::Asset::text("cat", "image/png", "");
        asset.size = Some((400, 200));
        let mut node = Node::new("p1cture1".parse().expect("a path"), "p", Shape::Rect);
        node.fills = Arc::from([zoba_doc::Fill {
            kind: FillKind::Image {
                asset: asset.into(),
                fit: zoba_file::Fit::Cover,
                crop,
            },
            opacity: 1.0,
            blend: zoba_file::Blend::Normal,
        }]);
        (node.w, node.h) = (w, h);
        place(&mut node, &mut Plain::default());
        (node.rect.w, node.rect.h)
    };
    let whole = [0.0, 0.0, 1.0, 1.0];
    assert_eq!(picture(Sizing::Hug, Sizing::Hug, whole), (400.0, 200.0));
    assert_eq!(
        picture(Sizing::Is(100.0), Sizing::Hug, whole),
        (100.0, 50.0)
    );
    assert_eq!(
        picture(Sizing::Hug, Sizing::Is(100.0), whole),
        (200.0, 100.0)
    );
    assert_eq!(
        picture(Sizing::Is(100.0), Sizing::Hug, [0.0, 0.0, 0.5, 1.0]),
        (100.0, 100.0),
        "only the part that shows counts"
    );
}

#[test]
fn scripts_draw_once_their_size_is_known() {
    let drawn = [
        json!({"type": "row", "name": "a", "w": "fill", "h": "fill", "x": 5, "y": 5, "children": [{"name": "b", "w": "fill", "h": 4}]}),
        json!({"type": "text", "name": "c", "size": 10, "text": "hey", "pin": "bottom-right"}),
    ];
    let mut measure = Plain {
        drawn: drawn.iter().map(resolved).collect(),
        measured: 0,
    };
    let mut node = resolved(
        &json!({"type": "row", "name": "R", "w": 100, "h": 50, "children": [{"type": "frame", "name": "s", "w": "fill", "h": "fill"}]}),
    );
    node.children[0].shape = Shape::Script {
        asset: None,
        inputs: Arc::default(),
        seed: id("s33d0001"),
        scope: Arc::new(Scope {
            doc: Arc::new(Document::new("", id("d0c00001"), id("page0001"))),
            theme: Theme::default(),
            depth: 0,
        }),
    };
    place(&mut node, &mut measure);
    let script = &node.children[0];
    assert_eq!(script.children[0].rect, Rect::new(5.0, 5.0, 90.0, 40.0));
    assert_eq!(
        script.children[0].children[0].rect,
        Rect::new(0.0, 0.0, 90.0, 4.0)
    );
    assert_eq!(script.children[1].rect, Rect::new(85.0, 37.5, 15.0, 12.5));
}

#[test]
fn frames_on_a_shared_baseline_are_laid_out_like_any_other() {
    let row = json!({"type": "row", "name": "R", "align": "baseline", "children": [
        {"type": "grid", "name": "G", "columns": 1, "padding": 1, "children": [
            {"name": "a", "w": 5, "h": 5}, {"name": "b", "w": 5, "h": 5}]},
        {"type": "column", "name": "C", "w": 10, "h": 40, "padding": [20, 0, 0], "children": [
            {"name": "c", "w": 4, "h": 10}, {"name": "d", "w": 4, "h": "fill"}]}]});
    assert_eq!(
        boxes(&row),
        "R 0,0 17x40; G 0,28 7x12; a 1,1 5x5; b 1,6 5x5; C 7,0 10x40; c 0,20 4x10; d 0,30 4x10"
    );
}

/// A tree of frames, texts and boxes.
pub(crate) fn tree() -> impl Strategy<Value = Json> {
    let side = prop_oneof![3 => (0..120u32).prop_map(|side| json!(side)), 2 => Just(json!("fill")), 2 => Just(json!("hug"))];
    let turn = prop_oneof![8 => Just(0), 1 => Just(90), 1 => -180..180i32];
    let limits = prop_oneof![6 => Just(json!({})), 1 => (0..50u32).prop_map(|least| json!({"minW": least, "minH": least})), 1 => (20..90u32).prop_map(|most| json!({"maxW": most, "maxH": most}))];
    let keys = (
        side.clone(),
        side,
        turn,
        prop::bool::weighted(0.15),
        -20..60i32,
        limits,
    )
        .prop_map(|(w, h, turn, free, x, limits)| {
            let mut keys = json!({"w": w, "h": h, "x": x, "y": x / 2});
            if turn != 0 {
                keys["rotate"] = json!(turn);
            }
            if free {
                keys["place"] = json!("free");
            }
            keys.as_object_mut()
                .expect("an object")
                .extend(limits.as_object().expect("an object").clone());
            keys
        });
    let leaf = (
        keys.clone(),
        prop_oneof![
            Just(json!({"type": "rect"})),
            "[a-z]{1,4}( [a-z]{1,6}){0,4}"
                .prop_map(|text| json!({"type": "text", "text": text, "size": 10}))
        ],
    )
        .prop_map(|(keys, leaf)| joined(keys, &leaf));
    leaf.prop_recursive(4, 40, 5, move |inner| {
        let layout = (prop::sample::select(vec!["free", "row", "column", "grid"]), prop::sample::select(vec!["start", "center", "end", "between", "around", "evenly"]), prop::sample::select(vec!["start", "center", "end", "stretch", "baseline"]), proptest::option::of(0..20u32), 0..12u32, any::<bool>(), 1..4u32);
        (keys.clone(), layout, vec(inner, 0..5)).prop_map(|(keys, (layout, justify, align, gap, padding, wrap, columns), children)| {
            let mut frame = json!({"type": "frame", "layout": layout, "justify": justify, "align": align, "padding": padding, "wrap": wrap, "columns": columns, "children": children});
            if let Some(gap) = gap {
                frame["gap"] = json!(gap);
            }
            joined(keys, &frame)
        })
    })
}

fn joined(mut keys: Json, more: &Json) -> Json {
    keys.as_object_mut()
        .expect("an object")
        .extend(more.as_object().expect("an object").clone());
    keys
}

proptest! {
    #![proptest_config(zoba_file::testing::config(384))]

    #[test]
    fn placing_again_changes_nothing(json in tree()) {
        let once = placed(&json);
        let mut twice = once.clone();
        place(&mut twice, &mut Plain::default());
        prop_assert_eq!(once, twice);
    }

    #[test]
    fn sizes_are_real_and_within_limits(json in tree()) {
        let mut wrong = None;
        placed(&json).walk(&mut |node| {
            let Rect { x, y, w, h } = node.rect;
            let fits = |size: f64, (least, most): (f64, f64)| size >= least - 1e-9 && size <= most.max(least) + 1e-9;
            if ![x, y, w, h].iter().all(|side| side.is_finite()) || !fits(w, node.w_limits) || !fits(h, node.h_limits) {
                wrong = Some((node.name.clone(), node.rect));
            }
        });
        prop_assert_eq!(wrong, None);
    }

    #[test]
    fn rows_and_columns_keep_order_and_never_overlap(json in tree()) {
        let mut wrong = None;
        placed(&json).walk(&mut |node| {
            let packed = matches!(node.layout.justify, Justify::Start | Justify::Center | Justify::End) || node.layout.has_gap;
            let wide = match node.layout.mode {
                LayoutMode::Row if packed && !node.layout.wrap => true,
                LayoutMode::Column if packed => false,
                _ => return,
            };
            let boxes: Vec<Rect> = node.children.iter().filter(|child| !child.free).map(Node::bounds).collect();
            for pair in boxes.windows(2) {
                let (end, start, gap) = if wide { (pair[0].right(), pair[1].x, node.layout.column_gap) } else { (pair[0].bottom(), pair[1].y, node.layout.row_gap) };
                if start - end < gap - 1e-6 {
                    wrong = Some((node.name.clone(), pair[0], pair[1]));
                }
            }
        });
        prop_assert_eq!(wrong, None);
    }

    #[test]
    fn a_frame_that_hugs_holds_what_is_in_it(json in tree()) {
        // Without anything that is given a size by what is around it.
        let calm = json.to_string().replace("\"fill\"", "\"hug\"").replace("\"minW\"", "\"minH\"").replace("stretch", "start");
        let json: Json = serde_json::from_str(&calm).expect("it is still JSON");
        let mut wrong = None;
        placed(&json).walk(&mut |node| {
            let Sides { top, right, bottom, left } = node.layout.padding;
            if node.shape != Shape::Frame || node.w != Sizing::Hug || node.h != Sizing::Hug || node.w_limits.1.is_finite() || !node.layout.has_gap || matches!(node.layout.mode, LayoutMode::Free) {
                return;
            }
            for child in node.children.iter().filter(|child| !child.free) {
                let bounds = child.bounds();
                if bounds.x < left - 1e-6 || bounds.y < top - 1e-6 || bounds.right() > node.rect.w - right + 1e-6 || bounds.bottom() > node.rect.h - bottom + 1e-6 {
                    wrong = Some((node.path.clone(), node.rect, bounds));
                }
            }
        });
        prop_assert_eq!(wrong, None);
    }
}
