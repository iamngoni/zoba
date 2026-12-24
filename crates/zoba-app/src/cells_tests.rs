//
//  Zoba
//  cells_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use gpui_kit::{Modifiers, point, px};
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

/// A design with a few variables, and nothing selected.
fn named(vars: &Json) -> Shot {
    let mut shot = Shot::with_design(&[json!({"id": "one00000", "type": "rect", "x": 0, "y": 0,
        "w": 50, "h": 50, "fill": "$ink"})]);
    shot.hand(|hand| hand.edit("Named some", |draft| draft.set_vars(&map(vars))));
    shot
}

fn few() -> Shot {
    named(
        &json!({"ink": {"value": "#17231F", "about": "All words"}, "gap": 16, "round": true,
        "font": "Inter"}),
    )
}

#[test]
fn a_variable_is_changed_in_its_line() {
    let mut shot = few();
    assert_eq!(shot.value("var.gap"), "16");
    shot.click("var.gap/value");
    shot.write("24");
    shot.press("up tab");
    // On to the next one that can be typed, which is beyond the switch.
    assert_eq!(shot.var("gap")["value"], 25);
    shot.write("Fraunces");
    shot.press("enter");
    assert_eq!(shot.var("font")["value"], "Fraunces");
    shot.click("var.round/value");
    assert_eq!(shot.var("round")["value"], false);
    // The sign in front of a number can be dragged.
    let sign = shot.place("var.gap/label").center();
    shot.drag(sign, sign + spot(-20.0, 0.0), Modifiers::default());
    assert_eq!(shot.var("gap")["value"], 15);
    // Its colour opens the box to mix one in.
    shot.click("var.ink/color");
    shot.click("paint.tint");
    shot.write("#223344");
    shot.press("enter escape");
    assert_eq!(shot.var("ink")["value"], "#223344");
    assert_eq!(shot.keys("one00000")["fill"], "$ink");
}

#[test]
fn something_gets_another_name_in_its_line() {
    let mut shot = few();
    shot.click_twice("var.ink:name");
    assert!(shot.types_in_panel());
    shot.write("words");
    // Its value is next.
    shot.press("tab");
    assert_eq!(shot.var("ink"), Json::Null);
    assert_eq!(shot.keys("one00000")["fill"], "$words");
    shot.write("#445566");
    shot.press("enter");
    assert_eq!(shot.var("words")["value"], "#445566");
    // The same from the menu, and somebody thinks better of it.
    shot.click_right("var.gap");
    shot.choose("Rename");
    shot.write("space");
    shot.press("escape");
    assert!(!shot.types_in_panel());
    assert_eq!(shot.var("gap")["value"], 16);
    // A name that is taken is refused.
    shot.click_twice("var.gap:name");
    shot.write("font");
    shot.press("enter");
    assert!(shot.label("message").contains("font"));
    assert_eq!(shot.var("gap")["value"], 16);
}

#[test]
fn something_new_is_named_at_once() {
    let mut shot = few();
    shot.click("add/variables");
    shot.choose("Number");
    assert!(shot.types_in_panel());
    shot.write("card/round");
    shot.press("tab");
    shot.write("18");
    shot.press("enter");
    assert_eq!(shot.var("card/round")["value"], 18);
    shot.click("add/themes");
    shot.choose("Light and dark");
    assert_eq!(shot.value("axis.mode"), "light, dark");
    shot.click("axis.mode/value");
    shot.write("light, dark, dim");
    shot.press("enter");
    let axes = shot.doc().axes().to_vec();
    let values: Vec<&str> = axes[0].values.iter().map(|own| &**own).collect();
    assert_eq!(values, ["light", "dark", "dim"]);
}

#[test]
fn the_menu_of_a_line_has_everything_else() {
    let mut shot = few();
    shot.click_right("var.ink");
    shot.choose("Say what it is for…");
    shot.write("Words and icons");
    shot.press("enter");
    assert_eq!(shot.var("ink")["about"], "Words and icons");
    // Nothing is an answer as well.
    shot.click_right("var.ink");
    shot.choose("Say what it is for…");
    shot.press("backspace enter");
    assert_eq!(shot.var("ink").get("about"), None);
    shot.click_right("var.gap");
    assert!(!shot.says("Select what uses it"), "nothing does");
    assert!(shot.says("Move down"));
    shot.choose("Move up");
    let first = |shot: &mut Shot| shot.doc().vars()[0].name.to_string();
    assert_eq!(first(&mut shot), "gap");
    shot.click_right("var.gap");
    assert!(!shot.says("Move up"));
    shot.press("escape");
    shot.hover("var.gap");
    shot.click("var.gap/remove");
    assert_eq!(first(&mut shot), "ink");
    shot.click_right("var.ink");
    shot.choose("Select what uses it");
    assert_eq!(shot.picked(), ["one00000"]);
    // The canvas has the keyboard.
    shot.press("right");
    assert_eq!(shot.keys("one00000")["x"], 1);
}

#[test]
fn a_long_list_shows_a_few_until_somebody_wants_all() {
    let all: serde_json::Map<_, _> = (0..40)
        .map(|at| (format!("size-{at:02}"), json!(at)))
        .collect();
    let mut shot = named(&Json::Object(all));
    assert!(shot.has("var.size-09") && !shot.has("var.size-10"));
    assert_eq!(shot.label("rest/variables"), "30 more");
    shot.click("rest/variables");
    assert!(shot.has("var.size-12"));
    // The end of the list, where one can have fewer again.
    shot.with(|shell, _, cx| {
        let cells = shell.read(cx).inspector().read(cx).cells().clone();
        cells
            .read(cx)
            .scroll()
            .set_offset(point(px(0.0), px(-500.0)));
    });
    assert_eq!(shot.label("rest/variables"), "Show fewer");
    shot.click("rest/variables");
    assert!(!shot.has("var.size-12"));
    // What is new is at the end, and comes into view.
    shot.click("add/variables");
    shot.choose("Words");
    assert!(shot.types_in_panel());
    let field = shot.place("var.words");
    let below = shot.place("export/these");
    assert!(field.bottom() < below.top(), "{field:?} is under {below:?}");
    shot.write("title");
    shot.press("enter");
    assert_eq!(shot.var("title")["value"], "Words");
    assert!(shot.has("var.size-39"));
}
