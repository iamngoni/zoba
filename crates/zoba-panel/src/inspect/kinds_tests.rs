//
//  Zoba
//  kinds_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for what only some kinds of layers have.

use serde_json::{Value as Json, json};
use zoba_doc::testing::map;

use crate::{inspect::Did, testing::Table};

fn with(layer: Json) -> Table {
    let id = layer["id"].as_str().unwrap().to_owned();
    let mut table = Table::new(&[layer]);
    table.pick(&[&id]);
    table
}

#[test]
fn icons_are_found_by_what_they_show() {
    let mut table = with(json!({"id": "ico00001", "type": "icon", "icon": "star"}));
    let own = |table: &Table, key: &str| table.keys("ico00001")[key].clone();
    assert_eq!(table.said("icon"), "star");
    assert_eq!(table.said("pack"), "[Lucide]");
    let offers = table.cell("icon").offers("bell");
    assert_eq!(&*offers[0].words, "bell");
    assert_eq!(&*offers[0].note, "Lucide");
    assert!(offers.len() > 1);
    assert!(table.typed("icon", "bell"));
    assert!(table.answer("pack", &Did::Chose(1)));
    assert!(table.typed("weight", "300"));
    assert_eq!(
        json!([
            own(&table, "icon"),
            own(&table, "pack"),
            own(&table, "weight")
        ]),
        json!(["bell", "phosphor", 300])
    );
    // Now from the other collection.
    assert_eq!(&*table.cell("icon").offers("bell")[0].note, "Phosphor");
    assert_eq!(table.said("fill.0"), "#000000, 100%");
}

#[test]
fn ellipses_and_polygons() {
    let mut table = with(json!({"id": "ell00001", "type": "ellipse", "w": 50, "h": 50}));
    assert_eq!(table.said("arc"), "From, round 0°, 360°");
    assert!(table.typed("arc", "-90, 180"));
    assert_eq!(table.keys("ell00001")["arc"], json!([-90, 180]));
    assert!(table.typed("hole", "60"));
    assert_eq!(table.keys("ell00001")["hole"], json!(0.6));
    assert_eq!(table.said("hole"), "Hollow 60%");

    let mut table = with(json!({"id": "pol00001", "type": "polygon", "w": 50, "h": 50}));
    assert_eq!(table.said("sides"), "Sides 3");
    assert!(table.typed("sides", "6.2"));
    assert_eq!(table.keys("pol00001")["sides"], 6);
    assert!(table.answer("sides", &Did::By(-10.0)));
    assert_eq!(table.said("sides"), "Sides 3");
}

#[test]
fn shapes_in_a_group_are_joined() {
    let mut table = with(json!({"id": "grp00001", "type": "group", "children": [
        {"id": "one00001", "type": "rect", "w": 50, "h": 50},
        {"id": "two00001", "type": "ellipse", "x": 30, "w": 50, "h": 50}]}));
    assert_eq!(table.said("combine"), "[Not joined]");
    for (at, word) in [
        (1, "union"),
        (2, "subtract"),
        (3, "intersect"),
        (4, "exclude"),
    ] {
        assert!(table.answer("combine", &Did::Chose(at)));
        let picked = table.hand.picked()[0].to_string();
        assert_eq!(table.keys(&picked)["combine"], word);
    }
    assert!(table.answer("combine", &Did::Chose(0)));
    let picked = table.hand.picked()[0].to_string();
    assert_eq!(table.keys(&picked)["combine"], Json::Null);
    assert!(!table.answer("combine", &Did::Chose(8)));
}

#[test]
fn paths_notes_and_web_pages() {
    let mut table = with(
        json!({"id": "pat00001", "type": "path", "d": "M0 0 H10 V10 Z",
        "w": 10, "h": 10}),
    );
    assert_eq!(table.said("rule"), "[Filled where it overlaps]");
    assert!(table.answer("rule", &Did::Chose(1)));
    assert_eq!(table.keys("pat00001")["rule"], "evenodd");

    let mut table = with(json!({"id": "not00001", "type": "note", "text": "Ask"}));
    assert!(table.typed("text", "Ask them\nfirst"));
    assert_eq!(table.keys("not00001")["text"], "Ask them\nfirst");
    assert_eq!(table.said("fill.0"), "#FEE79A, 100%");

    let mut table = with(json!({"id": "web00001", "type": "web", "url": "https://example.com"}));
    assert_eq!(table.said("url"), "https://example.com");
    assert_eq!(table.said("device"), "[Desktop]");
    assert_eq!(table.said("zoom"), "Zoom 100%");
    assert!(table.typed("zoom", "50"));
    assert!(table.typed("scroll", "0, 400"));
    assert_eq!(table.keys("web00001")["zoom"], json!(0.5));
    assert_eq!(table.keys("web00001")["scroll"], json!([0, 400]));
    assert!(!table.typed("scroll", "400"));
    // An address means itself.
    assert!(!table.cell("url").can_follow());
}

#[test]
fn a_mask_is_only_said_where_there_is_one() {
    let mut table = with(json!({"id": "one00001", "type": "rect", "w": 50, "h": 50}));
    assert!(table.panel().cell("mask").is_none());
    table.edit(|draft| draft.update(&"one00001".parse().unwrap(), &map(&json!({"mask": true}))));
    assert_eq!(table.said("mask"), "Shows others only where it is [x]");
}

#[test]
fn frames_have_a_theme_of_their_own() {
    let mut table = with(json!({"id": "box00001", "type": "frame", "children": [
        {"id": "txt00001", "type": "text", "text": "Rent"}]}));
    assert!(table.panel().section("theme").is_none());
    table.edit(|draft| draft.set_axes(&map(&json!({"mode": ["light", "dark"], "brand": ["one"]}))));
    // What has only one value leaves nothing to choose.
    assert!(table.panel().cell("theme.brand").is_none());
    assert_eq!(table.said("theme.mode"), "Mode [As around it]");
    assert!(table.answer("theme.mode", &Did::Chose(2)));
    assert_eq!(table.keys("box00001")["theme"], json!({"mode": "dark"}));
    assert_eq!(table.said("theme.mode"), "Mode [Dark]");
    assert!(table.answer("theme.mode", &Did::Chose(0)));
    assert_eq!(table.keys("box00001")["theme"], Json::Null);
    table.pick(&["txt00001"]);
    assert!(table.panel().section("theme").is_none());
}

#[test]
fn agents_get_a_note() {
    let mut table = with(json!({"id": "one00001", "type": "rect", "w": 50, "h": 50}));
    assert!(table.typed("about", "$5 a month at most"));
    assert_eq!(table.keys("one00001")["about"], "$5 a month at most");
    assert_eq!(table.said("about"), "$5 a month at most");
    assert!(table.typed("about", ""));
    assert_eq!(table.keys("one00001")["about"], Json::Null);
}
