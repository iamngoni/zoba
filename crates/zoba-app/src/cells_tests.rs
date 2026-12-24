//
//  Zoba
//  cells_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use gpui_kit::Modifiers;
use serde_json::{Value as Json, json};
use zoba_doc::testing::map;

use crate::{
    shots::Shot,
    testing::{rect, spot},
};

/// A design with one layer, which is selected.
fn one(layer: &Json) -> Shot {
    let mut shot = Shot::with_design(std::slice::from_ref(layer));
    shot.pick(&[layer["id"].as_str().unwrap()]);
    shot
}

fn frame() -> Json {
    json!({"id": "box00000", "type": "frame", "w": 300, "h": 200, "layout": "row",
        "fill": "#FFFFFF", "children": [rect("in000000", 0.0, 0.0, 20.0, 20.0)]})
}

#[test]
fn a_switch_turns_something_on_and_off() {
    let mut shot = one(&frame());
    assert_eq!(shot.label("clip"), "Cutting off");
    shot.click("clip");
    assert_eq!(shot.keys("box00000")["clip"], json!(true));
    shot.click("clip");
    assert_eq!(shot.keys("box00000").get("clip"), None);
}

#[test]
fn one_of_several_is_picked_from_a_menu() {
    let mut shot = one(&frame());
    assert_eq!(shot.value("layout"), "Row");
    shot.click("layout");
    shot.choose("Column");
    assert_eq!(shot.keys("box00000")["layout"], json!("column"));
    assert_eq!(shot.value("layout"), "Column");
}

#[test]
fn the_nine_places_are_in_a_window_of_their_own() {
    let mut shot = one(&frame());
    shot.click("align");
    shot.click("spot/1/1");
    let keys = shot.keys("box00000");
    assert_eq!([&keys["justify"], &keys["align"]], ["center", "center"]);
    // It stays open to try another one.
    shot.click("spot/2/0");
    let keys = shot.keys("box00000");
    assert_eq!(keys["justify"], json!("end"));
    shot.press("escape");
    assert!(!shot.has("spot/1/1"));
}

#[test]
fn coats_are_added_hidden_and_removed() {
    let mut shot = one(&rect("one00000", 0.0, 0.0, 50.0, 50.0));
    shot.click("add/fill");
    let fills = shot.keys("one00000")["fill"].clone();
    assert_eq!(fills.as_array().map(Vec::len), Some(2), "{fills}");
    shot.hover("fill.0");
    shot.click("fill.0/eye");
    let fills = shot.keys("one00000")["fill"].clone();
    let hidden = |at: usize| fills[at].get("hidden") == Some(&json!(true));
    assert!(hidden(0) ^ hidden(1), "{fills}");
    // The eye stays, to show it again.
    shot.hover("w");
    assert!(shot.has("fill.0/eye"));
    shot.click("fill.0/eye");
    shot.hover("fill.1");
    shot.click("fill.1/remove");
    assert_eq!(shot.keys("one00000")["fill"], json!("#D0D4DA"));
    shot.click("fill.0/share");
    shot.write("40");
    shot.press("enter");
    assert_eq!(shot.keys("one00000")["fill"], json!("#D0D4DA66"));
}

#[test]
fn borders_and_effects_have_lines_of_their_own() {
    let mut shot = one(&rect("one00000", 0.0, 0.0, 50.0, 50.0));
    shot.click("add/border");
    assert!(shot.keys("one00000").get("stroke").is_some());
    shot.click("stroke.0.width");
    shot.write("3");
    shot.press("enter");
    assert_eq!(shot.keys("one00000")["stroke"]["width"], json!(3));
    shot.click("add/effects");
    shot.choose("Shadow");
    let effects = shot.keys("one00000")["effects"].clone();
    assert_eq!(effects[0]["effect"], json!("shadow"), "{effects}");
    let label = shot.place("effects.0.blur/label").center();
    shot.drag(label, label + spot(20.0, 0.0), Modifiers::default());
    let after = shot.keys("one00000")["effects"].clone();
    assert_ne!(effects[0]["blur"], after[0]["blur"]);
}

#[test]
fn a_cell_can_follow_a_variable() {
    let mut shot = one(&rect("one00000", 0.0, 0.0, 50.0, 50.0));
    shot.hand(|hand| {
        hand.edit("Added a colour", |draft| {
            draft.set_vars(&map(&json!({"brand": "#2F9E80", "room": 24})))
        });
    });
    // By typing its name.
    shot.click("fill.0");
    shot.write("$br");
    assert_eq!(shot.label(("offer", 0_usize)), "brand");
    shot.press("enter");
    assert_eq!(shot.keys("one00000")["fill"], json!("$brand"));
    // From the menu of the cell, and back to a plain colour.
    shot.click_right("fill.0");
    shot.choose("Stop following brand");
    assert_eq!(shot.keys("one00000")["fill"], json!("#2F9E80"));
    shot.click_right("w");
    shot.choose("Follow a variable…");
    assert_eq!(shot.label(("offer", 0_usize)), "room");
    shot.press("down enter");
    assert_eq!(shot.keys("one00000")["w"], json!("$room"));
}

#[test]
fn several_layers_are_changed_together() {
    let mut shot = Shot::with_design(&[
        rect("one00000", 0.0, 0.0, 50.0, 50.0),
        rect("two00000", 90.0, 0.0, 70.0, 50.0),
    ]);
    shot.pick(&["one00000", "two00000"]);
    shot.click("w");
    shot.write("+10");
    shot.press("enter");
    let wide = ["one00000", "two00000"].map(|id| shot.keys(id)["w"].clone());
    assert_eq!(wide, [json!(60), json!(80)]);
    // The buttons above line them up.
    shot.click("line-up/0");
    let left = ["one00000", "two00000"].map(|id| shot.keys(id).get("x").cloned());
    assert_eq!(left[0], left[1]);
}
