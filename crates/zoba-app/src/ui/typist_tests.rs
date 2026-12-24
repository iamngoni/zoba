//
//  Zoba
//  typist_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use gpui_kit::Modifiers;
use serde_json::json;

use crate::{shots::Shot, testing::rect};

fn two() -> Shot {
    let mut shot = Shot::with_design(&[
        rect("one00000", 10.0, 20.0, 100.0, 50.0),
        rect("two00000", 10.0, 90.0, 60.0, 50.0),
    ]);
    shot.pick(&["one00000"]);
    shot
}

#[test]
fn a_field_takes_what_is_typed() {
    let mut shot = two();
    assert_eq!(shot.value("w"), "100");
    shot.click("w");
    shot.write("240");
    shot.press("enter");
    assert_eq!(shot.keys("one00000")["w"], json!(240));
    assert_eq!(shot.value("w"), "240");
    // The canvas has the keyboard again.
    shot.press("right");
    assert_eq!(shot.keys("one00000")["x"], json!(11));
}

#[test]
fn escape_leaves_a_field_as_it_was() {
    let mut shot = two();
    shot.click("w");
    shot.write("7");
    shot.press("escape");
    assert_eq!(shot.keys("one00000")["w"], json!(100));
    assert_eq!(shot.value("w"), "100");
}

#[test]
fn tab_goes_from_field_to_field() {
    let mut shot = two();
    shot.click("x");
    shot.write("30");
    shot.press("tab");
    shot.write("40");
    shot.press("tab");
    shot.write("50");
    shot.press("shift-tab");
    shot.write("41");
    shot.press("enter");
    let keys = shot.keys("one00000");
    assert_eq!([&keys["x"], &keys["y"], &keys["w"]], [30, 41, 50]);
}

#[test]
fn arrows_go_step_by_step() {
    let mut shot = two();
    shot.click("w");
    shot.press("up up shift-up down");
    assert_eq!(shot.keys("one00000")["w"], json!(111));
    // What was typed counts first.
    shot.press("cmd-a");
    shot.write("20");
    shot.press("up");
    assert_eq!(shot.keys("one00000")["w"], json!(21));
    shot.press("escape");
    assert_eq!(shot.keys("one00000")["w"], json!(21));
}

#[test]
fn going_elsewhere_keeps_what_is_typed() {
    let mut shot = two();
    shot.click("w");
    shot.write("70");
    shot.click("h");
    assert_eq!(shot.keys("one00000")["w"], json!(70));
    shot.write("80");
    // Another layer is selected, and it isn't changed.
    shot.click("row/two00000");
    assert_eq!(shot.keys("one00000")["h"], json!(80));
    assert_eq!(shot.keys("two00000")["h"], json!(50));
    assert_eq!(shot.picked(), ["two00000"]);
}

#[test]
fn a_list_offers_what_fits() {
    let row = json!({"id": "row00000", "type": "frame", "w": 90, "h": 40, "layout": "row",
        "children": [rect("in000000", 0.0, 0.0, 20.0, 20.0)]});
    let mut shot = Shot::with_design(&[json!({"id": "box00000", "type": "frame",
        "w": 300, "h": 200, "children": [row]})]);
    shot.pick(&["row00000"]);
    shot.click("w");
    shot.write("fi");
    assert_eq!(shot.label(("offer", 0_usize)), "Fill");
    shot.press("enter");
    assert_eq!(shot.keys("row00000")["w"], json!("fill"));
    // Everything there is to choose from.
    shot.hover("w");
    shot.click("w/offers");
    let labels = [0_usize, 1].map(|at| shot.label(("offer", at)));
    assert_eq!(labels, ["Fill", "Hug"]);
    // The arrows go through it, and Escape closes only the list at first.
    assert_eq!(shot.find(("offer", 0_usize)).selected(), Some(true));
    shot.press("down enter");
    assert_eq!(shot.value("w"), "Hug");
    shot.hover("w");
    shot.click("w/offers");
    shot.press("escape");
    assert!(!shot.has(("offer", 0_usize)));
    shot.write("9");
    shot.press("escape");
    assert_eq!(shot.value("w"), "Hug");
    // One of them is taken with a click.
    shot.hover("w");
    shot.click("w/offers");
    shot.click(("offer", 2_usize));
    assert!(shot.keys("row00000")["w"].is_number());
    assert!(!shot.has(("offer", 0_usize)));
}

#[test]
fn a_label_is_dragged_to_change_a_number() {
    let mut shot = two();
    let at = shot.place("w/label").center();
    shot.drag(
        at,
        at + crate::testing::spot(20.0, 0.0),
        Modifiers::default(),
    );
    assert_eq!(shot.keys("one00000")["w"], json!(110));
    shot.drag(at, at + crate::testing::spot(-8.0, 0.0), Modifiers::shift());
    assert_eq!(shot.keys("one00000")["w"], json!(70));
    // It is taken back in one go.
    shot.press("cmd-z");
    assert_eq!(shot.keys("one00000")["w"], json!(110));
    // A click on it is for typing.
    shot.click("w/label");
    shot.write("9");
    shot.press("enter");
    assert_eq!(shot.keys("one00000")["w"], json!(9));
}
