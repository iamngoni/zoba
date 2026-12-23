//
//  Zoba
//  turned_tests.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for layers that are turned.

#![allow(
    clippy::unwrap_used,
    clippy::needless_pass_by_value,
    reason = "tests may be blunt"
)]

use proptest::prelude::*;
use serde_json::{Value as Json, json};

use super::*;
use crate::testing::{bring, layer};

fn near(json: &Json, wanted: f64) -> bool {
    (json.as_f64().unwrap() - wanted).abs() < 0.01
}

#[test]
fn text_is_turned_once_it_is_known_how_big_it_is() {
    let text = json!({"type": "text", "id": "words", "content": "Rent", "fontSize": 20, "x": 100, "y": 50, "rotation": 90, "fill": "#000"});
    let made = bring(json!([text]));
    // Four letters of 10 on a line of 25, turned against the clock.
    let words = layer(&made.file, "words");
    assert!(near(&words["x"], 100.0 + 12.5 - 20.0), "{words}");
    assert!(near(&words["y"], 50.0 - 20.0 - 12.5), "{words}");
    assert_eq!(words["rotate"], -90);
}

#[test]
fn a_group_is_turned_about_where_its_children_start() {
    let group = json!({"type": "group", "id": "pair", "x": 10, "y": 10, "rotation": 180, "children": [
        {"type": "rectangle", "id": "a", "x": 20, "y": 0, "width": 10, "height": 10},
        {"type": "rectangle", "id": "b", "x": 40, "y": 0, "width": 10, "height": 10},
    ]});
    let made = bring(json!([group]));
    // Its box goes from 20 to 50. Half a turn puts that at -50 to -20.
    let pair = layer(&made.file, "pair");
    let node = &crate::testing::drawn(&made.file)[0];
    assert!(
        (node.rect.x - (10.0 - 50.0)).abs() < 0.01,
        "{:?}",
        node.rect
    );
    assert!(
        (node.rect.y - (10.0 - 10.0)).abs() < 0.01,
        "{:?}",
        node.rect
    );
    assert!(near(&pair["x"], 10.0 - 50.0 - 20.0), "{pair}");
}

#[test]
fn a_hidden_layer_has_no_size_and_stays_where_it_is() {
    let made = bring(
        json!([{"type": "frame", "id": "card", "layout": "none", "enabled": false, "children": [
            {"type": "text", "id": "words", "content": "Rent", "x": 5, "y": 6, "flipX": true},
        ]}]),
    );
    assert_eq!(layer(&made.file, "words")["x"], 5);
}

#[test]
fn a_layer_in_a_library_is_turned_there() {
    use crate::testing::{Files, bring_with, design};
    let kit = design(
        json!([{"type": "text", "id": "words", "reusable": true, "content": "Rent", "fontSize": 20, "flipX": true}]),
    );
    let mut page =
        design(json!([{"type": "ref", "id": "use", "ref": "kit:words", "x": 0, "y": 0}]));
    page["imports"] = json!({"kit": "kit.pen"});
    let files = Files(vec![("kit.pen", kit.to_string().into_bytes())]);
    let made = bring_with(&page, &files);
    assert_eq!(layer(&made.libraries[0].1, "words")["x"], -40);
    assert_eq!(layer(&made.file, "use")["x"], -40);
}

/// Where a point of a node ends up in Pen: mirrored across its left or top
/// edge, then turned about its corner.
fn in_pen(turned: &Turned, (x, y): (f64, f64)) -> (f64, f64) {
    let x = if turned.flip.0 { -x } else { x };
    let y = if turned.flip.1 { -y } else { y };
    let (sin, cos) = turned.degrees.to_radians().sin_cos();
    (turned.x + x * cos + y * sin, turned.y - x * sin + y * cos)
}

/// Where the same point ends up here, with the layer at `at`.
fn in_zoba(turned: &Turned, at: (f64, f64), size: (f64, f64), (x, y): (f64, f64)) -> (f64, f64) {
    let middle = (size.0 / 2.0, size.1 / 2.0);
    let (x, y) = (x - middle.0, y - middle.1);
    let x = if turned.flip.0 { -x } else { x };
    let y = if turned.flip.1 { -y } else { y };
    let (sin, cos) = (-turned.degrees).to_radians().sin_cos();
    (
        at.0 + middle.0 + x * cos - y * sin,
        at.1 + middle.1 + x * sin + y * cos,
    )
}

proptest! {
    #![proptest_config(zoba_file::testing::config(512))]

    #[test]
    fn a_turned_layer_covers_what_the_node_did(
        x in -500.0..500.0, y in -500.0..500.0, w in 0.0..300.0, h in 0.0..300.0,
        degrees in -360.0..360.0, across: bool, down: bool,
        point in (0.0..1.0, 0.0..1.0),
    ) {
        let turned = Turned { x, y, degrees, flip: (across, down) };
        let at = upright(&turned, (0.0, 0.0), (w, h));
        let point = (point.0 * w, point.1 * h);
        let (pen, zoba) = (in_pen(&turned, point), in_zoba(&turned, at, (w, h), point));
        prop_assert!((pen.0 - zoba.0).abs() < 1e-6 && (pen.1 - zoba.1).abs() < 1e-6, "{pen:?} {zoba:?}");
    }
}
