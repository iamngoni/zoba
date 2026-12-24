//
//  Zoba
//  pick_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use std::sync::Arc;

use serde_json::json;
use zoba_doc::testing::path;

use super::*;
use crate::testing::{page, view};

/// A screen with two cards on it. Each has a row with a label and a dot in it.
fn bills() -> Arc<View> {
    let card = |name: &str, y: i32| {
        json!({"id": format!("card000{name}"), "type": "frame", "x": 10, "y": y, "w": 180,
            "h": 80, "fill": "#17231F", "children": [
            {"id": format!("row0000{name}"), "type": "frame", "x": 10, "y": 10, "w": 100, "h": 40,
             "fill": "#2F9E80", "children": [
                {"id": format!("label00{name}"), "type": "rect", "w": 40, "h": 40,
                 "fill": "#FFFFFF"},
                {"id": format!("dot0000{name}"), "type": "rect", "x": 60, "w": 40, "h": 40,
                 "fill": "#FFFFFF"},
            ]},
        ]})
    };
    view(&[
        json!({"id": "screen00", "type": "frame", "w": 200, "h": 300, "fill": "#FFFFFF",
            "children": [card("A", 10), card("B", 110)]}),
        json!({"id": "loose000", "type": "rect", "x": 300, "w": 50, "h": 50, "fill": "#FFFFFF"}),
    ])
}

/// What a click means when these are selected.
fn click(view: &View, at: (f64, f64), picked: &[&str]) -> Option<String> {
    let picked: Vec<Path> = picked.iter().map(|own| path(own)).collect();
    let chain = view.at(page(), at, 0.0);
    meant(view, &chain, &picked, false).map(|path| path.to_string())
}

/// On the label in the first card.
const LABEL_A: (f64, f64) = (30.0, 30.0);
const DOT_A: (f64, f64) = (90.0, 30.0);
const LABEL_B: (f64, f64) = (30.0, 130.0);

#[test]
fn a_click_means_what_is_directly_on_a_screen() {
    let view = bills();
    assert_eq!(click(&view, LABEL_A, &[]).as_deref(), Some("card000A"));
    assert_eq!(click(&view, (5.0, 5.0), &[]).as_deref(), Some("screen00"));
    assert_eq!(
        click(&view, (310.0, 10.0), &[]).as_deref(),
        Some("loose000")
    );
    assert_eq!(click(&view, (500.0, 10.0), &[]), None);
    // With another screen selected it is still what is on this one.
    let there = click(&view, LABEL_A, &["loose000"]);
    assert_eq!(there.as_deref(), Some("card000A"));
    assert_eq!(
        click(&view, LABEL_A, &["screen00"]).as_deref(),
        Some("card000A")
    );
}

#[test]
fn a_click_stays_as_deep_as_one_is() {
    let view = bills();
    let click = |at, picked: &str| click(&view, at, &[picked]).unwrap();
    assert_eq!(click(DOT_A, "label00A"), "dot0000A");
    assert_eq!(click(LABEL_B, "card000A"), "card000B");
    // The label's neighbours, the row's and the card's.
    assert_eq!(click(LABEL_B, "label00A"), "card000B");
    assert_eq!(click((150.0, 30.0), "label00A"), "card000A");
}

#[test]
fn a_double_click_goes_further_in_and_command_all_the_way() {
    let view = bills();
    let chain = view.at(page(), LABEL_A, 0.0);
    let deeper = |picked: &str| deeper(&view, &chain, &[path(picked)]).unwrap().to_string();
    assert_eq!(deeper("card000A"), "row0000A");
    assert_eq!(deeper("row0000A"), "label00A");
    assert_eq!(deeper("label00A"), "label00A");
    assert_eq!(deeper("loose000"), "card000A");
    let all_the_way = meant(&view, &chain, &[], true).unwrap();
    assert_eq!(all_the_way, path("label00A"));
}

#[test]
fn layers_inside_others_go_with_them() {
    let view = bills();
    let some = ["label00A", "card000A", "dot0000B"].map(path);
    assert_eq!(outermost(&view, &some), ["card000A", "dot0000B"].map(path));
}
