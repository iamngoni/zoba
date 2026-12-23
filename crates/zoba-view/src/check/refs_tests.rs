//
//  Zoba
//  refs_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for finding what refers to nothing or does not work.

use serde_json::json;
use zoba_doc::testing::design_with;
use zoba_draw::Look;
use zoba_file::{Asset, Id};

use crate::{
    Views, Weight,
    testing::{page, studio, wrong},
};

#[test]
fn icons_that_are_not_there_come_with_others_that_are() {
    let found = wrong(&[
        json!({"id": "aaaaaaa1", "type": "icon", "icon": "arrow-lefty", "w": 24, "h": 24}),
        json!({"id": "aaaaaaa2", "type": "icon", "icon": "arrow-left", "w": 24, "h": 24}),
        json!({"id": "aaaaaaa3", "type": "icon", "icon": "homes", "w": 24, "h": 24}),
        json!({"id": "aaaaaaa4", "type": "icon", "icon": "homes", "w": 24, "h": 24}),
    ]);
    assert_eq!(found.len(), 2, "{found:?}");
    assert!(
        found[0].contains("lucide has no icon `arrow-lefty`"),
        "{found:?}"
    );
    assert!(found[1].contains("`aaaaaaa3`") && found[1].contains("`aaaaaaa4`"));
}

#[test]
fn a_font_nobody_has_is_named_once() {
    let found = wrong(&[
        json!({"id": "aaaaaaa1", "type": "text", "name": "One", "text": "a", "font": "Nobody Sans", "x": 0}),
        json!({"id": "aaaaaaa2", "type": "text", "name": "Two", "text": "b", "font": "Nobody Sans", "x": 90}),
        json!({"id": "aaaaaaa3", "type": "text", "name": "Three", "text": "c", "font": "Nobody Sans", "x": 180}),
    ]);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        found[0].starts_with("\"One\" (`aaaaaaa1`) and 2 others: the font \"Nobody Sans\""),
        "{found:?}"
    );
}

#[test]
fn shaders_that_can_not_run_are_told_with_the_line() {
    let good = "uniform float amount;\nhalf4 main(float2 at) { return half4(amount); }";
    let bad = "half4 main(float2 at) {\n  return half4(nothing);\n}";
    let assets = [
        Asset::text("good", "text/x-shader", good),
        Asset::text("bad", "text/x-shader", bad),
    ];
    let [good, bad] = [0, 1].map(|at: usize| assets[at].id.to_string());
    let shader = |id: &str, asset: &str, inputs: serde_json::Value| {
        json!({"id": id, "type": "rect", "w": 9, "h": 9,
               "fill": {"paint": "shader", "asset": asset, "inputs": inputs}})
    };
    let doc = design_with(
        &assets,
        &[
            shader("aaaaaaa1", &good, json!({"amount": 1})),
            shader("aaaaaaa2", &good, json!({"amout": 1})),
            shader("aaaaaaa3", &bad, json!({})),
            shader("aaaaaaa4", "gone-123456", json!({})),
        ],
    );
    let view = Views::new(&studio()).of(&doc);
    let tops: Vec<Id> = doc.children(&page().into()).to_vec();
    let found = view.check(&tops, &Look::default());
    let words: Vec<_> = found.iter().map(ToString::to_string).collect();
    assert_eq!(found.len(), 3, "{words:?}");
    assert!(
        words
            .iter()
            .any(|text| text.contains("`aaaaaaa3`") && text.contains("line 2"))
    );
    assert!(
        words
            .iter()
            .any(|text| text.contains("`gone-123456` isn't in the file"))
    );
    let input = &found[2];
    assert_eq!(input.weight(), Weight::Likely);
    assert!(
        words[2].contains("takes no `amout`. It takes `amount`"),
        "{words:?}"
    );
}

#[test]
fn scripts_that_fail_say_why() {
    let assets = [Asset::text("bars", "text/javascript", "nothing.at.all")];
    let id = assets[0].id.to_string();
    let doc = design_with(
        &assets,
        &[json!({"id": "aaaaaaa1", "type": "script", "asset": id, "w": 40, "h": 40})],
    );
    let view = Views::new(&studio()).of(&doc);
    let found = view.check(&["aaaaaaa1".parse().unwrap()], &Look::default());
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].weight(), Weight::Broken);
    assert!(
        found[0].to_string().contains("its script doesn't run"),
        "{}",
        found[0]
    );
}
