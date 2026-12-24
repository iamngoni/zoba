//
//  Zoba
//  laid_tests.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for where everything in a layer is.

use serde_json::json;
use zoba_doc::testing::path;

use super::*;
use crate::testing::{page, screen, view};

fn near(a: Rect, b: Rect) -> bool {
    [(a.x, b.x), (a.y, b.y), (a.w, b.w), (a.h, b.h)]
        .iter()
        .all(|(a, b)| (a - b).abs() < 1e-6)
}

#[test]
fn everything_knows_its_place_on_the_page() {
    let view = view(&[json!({
        "id": "screen01", "type": "frame", "x": 100, "y": 50, "w": 200, "h": 100, "rotate": 90,
        "children": [
            {"id": "gr0up001", "type": "group", "x": 10, "y": 10, "children": [
                {"id": "b0x00001", "type": "rect", "x": 5, "y": 5, "w": 20, "h": 10},
            ]},
        ],
    })]);
    let laid = view.page(page()).pop().unwrap();
    let placed = laid.placed();
    assert!(near(placed.bounds(), Rect::new(150.0, 0.0, 100.0, 200.0)));
    assert!(placed.parent.is_none());
    let group = laid.find(&path("gr0up001")).unwrap();
    let shape = laid.find(&path("b0x00001")).unwrap();
    // A group is where its shapes are.
    assert!(near(group.bounds(), shape.bounds()));
    // 15, 15 in the frame, which is turned about its middle at 200, 100.
    assert!(near(shape.bounds(), Rect::new(225.0, 15.0, 10.0, 20.0)));
    assert_eq!(shape.parent.unwrap().path, path("gr0up001"));
    let (x, y) = shape.corners()[0];
    assert!(
        (x - 235.0).abs() < 1e-6 && (y - 15.0).abs() < 1e-6,
        "{x} {y}"
    );
    assert!(laid.find(&path("n0ne0001")).is_none());
}

#[test]
fn walking_can_leave_things_out() {
    let view = view(&[json!({
        "id": "screen01", "type": "frame", "children": [
            {"id": "card0001", "type": "frame", "children": [
                {"id": "t1tle001", "type": "text", "text": "Rent", "font": "Geist"},
            ]},
            {"id": "ic0n0001", "type": "icon", "icon": "home", "pack": "material-rounded"},
        ],
    })]);
    let laid = view.page(page()).pop().unwrap();
    let mut seen = Vec::new();
    laid.walk(&mut |placed| {
        seen.push(placed.node.path.to_string());
        placed.node.path != path("card0001")
    });
    assert_eq!(seen, ["screen01", "card0001", "ic0n0001"]);
    let families: Vec<&str> = laid.families.iter().map(|family| &**family).collect();
    assert_eq!(families, ["Geist", "Material Symbols Rounded"]);
}

#[test]
fn a_layer_knows_what_is_around_it() {
    let view = view(&[screen("scrnAAAA", 0.0)]);
    let laid = &view.page(page())[0];
    let card = "cardAAAA".parse().unwrap();
    let names: Vec<String> = laid
        .line(&card)
        .iter()
        .map(|placed| placed.node.path.to_string())
        .collect();
    assert_eq!(names, ["scrnAAAA", "cardAAAA"]);
    assert_eq!(
        laid.line(&card)[1].bounds(),
        laid.find(&card).unwrap().bounds()
    );
    assert!(laid.line(&"n0where1".parse().unwrap()).is_empty());
}
