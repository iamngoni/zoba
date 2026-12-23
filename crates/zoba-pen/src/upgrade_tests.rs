//
//  Zoba
//  upgrade_tests.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for what older versions wrote.

#![allow(
    clippy::unwrap_used,
    clippy::needless_pass_by_value,
    reason = "tests may be blunt"
)]

use super::*;

fn now(kind: &str, keys: Json) -> (String, Json) {
    let keys = keys.as_object().unwrap().clone();
    let (kind, keys) = upgrade(kind.to_owned(), keys);
    (kind, Json::Object(keys))
}

#[test]
fn icons_and_notes_have_new_names() {
    let old = json!({"iconFontFamily": "lucide", "iconFontName": "house"});
    let new = json!({"library": "lucide", "icon": "house"});
    assert_eq!(now("icon_font", old), ("icon".to_owned(), new));
    assert_eq!(now("prompt", json!({})).0, "note");
    assert_eq!(now("context", json!({})).0, "note");
    assert_eq!(now("rect", json!({})).0, "rectangle");
    // A name from both versions keeps the newer value.
    let both = json!({"effects": [1], "effect": [2]});
    assert_eq!(now("frame", both).1, json!({"effect": [2]}));
}

#[test]
fn a_stroke_was_one_object() {
    let old = json!({"stroke": {"align": "inside", "thickness": {"top": 1}, "fill": "#DDD",
        "cap": "round", "join": "bevel", "dashPattern": [4, 2]}});
    let new = json!({"stroke": "#DDD", "strokeWidth": {"top": 1}, "strokeAlignment": "inner",
        "strokeLinecap": "round", "strokeLinejoin": "bevel", "strokeDash": [4, 2]});
    assert_eq!(now("frame", old).1, new);
    let outside = json!({"stroke": {"align": "outside", "thickness": 1}});
    assert_eq!(now("frame", outside).1["strokeAlignment"], "outer");
    let center = json!({"stroke": {"align": "center", "thickness": 1}});
    assert_eq!(now("frame", center).1["strokeAlignment"], "center");
    // One that is only a paint is new already.
    for new in [
        json!({"stroke": "#DDD"}),
        json!({"stroke": {"type": "color", "color": "#DDD"}}),
        json!({"stroke": {"type": "gradient", "fill": 1}}),
    ] {
        assert_eq!(now("frame", new.clone()).1, new);
    }
}

#[test]
fn a_line_is_a_path_now() {
    let (kind, keys) = now("line", json!({"width": 100, "height": 0}));
    assert_eq!(kind, "path");
    assert_eq!(keys["geometry"], "M0 0L1 1");
    assert_eq!(keys["viewBox"], json!([0, 0, 1, 1]));
}
