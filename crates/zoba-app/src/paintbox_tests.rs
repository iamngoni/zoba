//
//  Zoba
//  paintbox_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for the box in which paint is mixed.

use gpui_kit::Modifiers;
use serde_json::{Value as Json, json};
use zoba_doc::{Draft, EditError, testing::map};
use zoba_file::Asset;

use super::*;
use crate::{
    look::Wanted,
    shots::{Shot, dueo},
    testing::{claude, edit},
};

const SHADER: &str = "// @label Ink\n// @color\nuniform vec4 ink;\n// @label Speed\n\
    // @default 0.5\nuniform float speed; // @range 0, 1\n\
    void mainImage(out vec4 o, in vec2 p) { o = ink * speed; }";

/// Claude changes the design, and the window hears of it.
fn have_changed(shot: &mut Shot, change: impl FnOnce(&mut Draft) -> Result<(), EditError>) {
    let board = shot.board();
    let design = shot.with(|_, _, cx| board.read(cx).design().clone());
    edit(&design, &claude(), change);
    shot.with(|_, _, cx| board.update(cx, Board::catch_up));
    shot.settle();
}

/// A window with one layer of paint, which is selected.
fn painted(fill: &Json) -> Shot {
    let mut shot = Shot::with_design(&[
        json!({"id": "card0001", "type": "rect", "w": 200, "h": 100, "fill": fill}),
        json!({"id": "other001", "type": "rect", "x": 300, "w": 80, "h": 80, "fill": "#C8452F"}),
    ]);
    let vars = map(&json!({"ink": "#17231F", "mint": "#2F9E80"}));
    have_changed(&mut shot, |draft| draft.set_vars(&vars));
    shot.pick(&["card0001"]);
    shot
}

fn fill(shot: &mut Shot) -> Json {
    shot.keys("card0001")["fill"].clone()
}

fn open_box(shot: &mut Shot) {
    shot.click("fill.0/paint");
    assert!(shot.has("paintbox"), "the box is open");
}

/// Whether something is the one that is selected.
fn is_on(shot: &mut Shot, id: impl Into<gpui_kit::ElementId>) -> bool {
    shot.find(id).selected() == Some(true)
}

fn ramp() -> Json {
    json!({"paint": "linear", "from": [0.5, 0], "to": [0.5, 1],
        "stops": [["#FF0000", 0], ["#0000FF", 1]]})
}

/// Drags across something, from one of its places to another. Its right and
/// bottom edges are beside it, so a press there is a hair further in.
fn drag_in(shot: &mut Shot, id: &'static str, from: (f32, f32), to: (f32, f32)) {
    let place = shot.place(id);
    let at = |(x, y): (f32, f32)| place.origin + point(place.size.width * x, place.size.height * y);
    let from = (from.0.min(0.996), from.1.min(0.996));
    shot.drag(at(from), at(to), Modifiers::default());
}

#[test]
fn a_colour_is_mixed() {
    let mut shot = painted(&json!("#FF0000"));
    open_box(&mut shot);
    // As bright and as strong as before, and another hue.
    drag_in(&mut shot, "paint/hue", (0.0, 0.5), (1.0 / 3.0, 0.5));
    assert_eq!(fill(&mut shot), "#00FF00");
    drag_in(&mut shot, "paint/field", (1.0, 0.0), (0.5, 0.0));
    assert_eq!(fill(&mut shot), "#80FF80");
    drag_in(&mut shot, "paint/clear", (1.0, 0.5), (0.25, 0.5));
    assert_eq!(fill(&mut shot), "#80FF8040");
    // Black is still a certain green.
    drag_in(&mut shot, "paint/field", (0.5, 0.0), (0.5, 1.0));
    assert_eq!(fill(&mut shot), "#00000040");
    drag_in(&mut shot, "paint/field", (0.5, 1.0), (1.0, 0.0));
    assert_eq!(fill(&mut shot), "#00FF0040");
    // Each of them is one change.
    shot.press("cmd-z cmd-z");
    assert_eq!(fill(&mut shot), "#80FF8040");
    shot.press("escape");
    assert!(!shot.has("paintbox"));
}

#[test]
fn the_box_closes_when_it_is_about_nothing() {
    let mut shot = painted(&json!("#FF0000"));
    open_box(&mut shot);
    shot.click("fill.0/paint");
    assert!(!shot.has("paintbox"), "a second press closes it");
    open_box(&mut shot);
    shot.pick(&[]);
    assert!(!shot.has("paintbox"), "nothing is selected any more");
}

#[test]
fn a_colour_follows_a_variable() {
    let mut shot = painted(&json!("#FF0000"));
    open_box(&mut shot);
    shot.click("paint/variable/mint");
    assert_eq!(fill(&mut shot), "$mint");
    assert!(is_on(&mut shot, "paint/variable/mint"));
    // What the page uses already is there to take too.
    assert_eq!(shot.label(("paint/used", 0_usize)), "#FF0000");
    assert_eq!(shot.label(("paint/used", 1_usize)), "#C8452F");
    shot.click(("paint/used", 1_usize));
    assert_eq!(fill(&mut shot), "#C8452F");
    // One from the screen is as solid as the old one.
    shot.click("paint.solid");
    shot.press("cmd-a");
    shot.write("50");
    shot.press("enter");
    assert_eq!(fill(&mut shot), "#C8452F80");
    let board = shot.board();
    shot.with(|shell, window, cx| {
        let floats = shell.read(cx).floats().clone();
        let name = Arc::from("fill.0");
        let own = open(
            "other",
            in_panel(&name),
            px(800.0),
            Bounds::default(),
            &board,
            &floats,
            None,
            window,
            cx,
        );
        own.update(cx, |own, cx| own.take_sample(Color::rgb(1, 2, 3), cx));
    });
    assert_eq!(fill(&mut shot), "#01020380");
}

#[test]
fn a_gradient_gets_colours_and_loses_them() {
    let mut shot = painted(&json!("#17231F"));
    open_box(&mut shot);
    shot.click("sort/Gradient");
    assert_eq!(fill(&mut shot)["paint"], "linear");
    assert!(is_on(&mut shot, "sort/Gradient"));
    // It can be taken hold of on the canvas at once.
    assert!(shot.hand(|hand| hand.coat().is_some()));
    // A press on the line adds a colour, and it goes along until the button
    // comes up. That is one change.
    drag_in(&mut shot, "paint/line", (0.25, 0.5), (0.6, 0.5));
    let own = fill(&mut shot);
    assert_eq!(own["stops"].as_array().unwrap().len(), 3);
    assert_eq!(own["stops"][1][1], 0.6);
    assert!(is_on(&mut shot, ("paint/stop", 1_usize)));
    assert_eq!(shot.hand(|hand| hand.stop()), Some(1));
    // A click on its mark leaves it there, and dragging takes it along.
    shot.click(("paint/stop", 1_usize));
    assert_eq!(fill(&mut shot)["stops"], own["stops"]);
    drag_in(&mut shot, "paint/line", (0.6, 0.5), (0.4, 0.5));
    assert_eq!(fill(&mut shot)["stops"][1][1], 0.4);
    shot.press("right shift-right left");
    assert_eq!(fill(&mut shot)["stops"][1][1], 0.5);
    // The field changes the one that is selected.
    drag_in(&mut shot, "paint/field", (0.2, 0.2), (0.0, 0.0));
    assert_eq!(fill(&mut shot)["stops"][1][0], "#FFFFFF");
    shot.press("tab");
    assert!(is_on(&mut shot, ("paint/stop", 2_usize)));
    shot.press("tab shift-tab shift-tab");
    assert!(is_on(&mut shot, ("paint/stop", 1_usize)));
    shot.click("paint/reverse");
    assert_eq!(fill(&mut shot)["stops"][2][0], own["stops"][0][0]);
    shot.press("backspace");
    assert_eq!(fill(&mut shot)["stops"].as_array().unwrap().len(), 2);
    // Two are left at least.
    shot.click("paint/remove");
    assert_eq!(fill(&mut shot)["stops"].as_array().unwrap().len(), 2);
}

#[test]
fn the_canvas_and_the_box_go_together() {
    let mut shot = painted(&ramp());
    open_box(&mut shot);
    assert!(shot.hand(|hand| hand.coat().is_some()));
    shot.hand(|hand| hand.pick_stop(1));
    assert!(is_on(&mut shot, ("paint/stop", 1_usize)));
    // Somebody is done with it on the canvas.
    shot.hand(zoba_hand::Hand::stop_coat);
    assert!(!shot.has("paintbox"));
    // The other way round it is the same.
    open_box(&mut shot);
    shot.press("escape");
    assert!(shot.hand(|hand| hand.coat().is_none()));
}

#[test]
fn a_mesh_has_its_points() {
    let mut shot = painted(&ramp());
    open_box(&mut shot);
    shot.click("sort/Mesh");
    assert_eq!(fill(&mut shot)["colors"].as_array().unwrap().len(), 4);
    shot.click(("paint/stop", 3_usize));
    drag_in(&mut shot, "paint/field", (0.5, 0.5), (0.0, 1.0));
    assert_eq!(fill(&mut shot)["colors"][3], "#000000");
    shot.press("tab");
    assert!(is_on(&mut shot, ("paint/stop", 0_usize)));
    // A plain colour is what is left of it, and the box stays.
    shot.click("sort/Colour");
    assert_eq!(fill(&mut shot), "#FF0000");
    assert!(shot.has("paintbox"));
}

/// The same window, and the design has a picture and a shader.
fn stocked() -> Shot {
    let mut shot = painted(&json!("#FF0000"));
    let mut png = std::io::Cursor::new(Vec::new());
    let photo = image::RgbaImage::from_pixel(8, 4, image::Rgba([47, 158, 128, 255]));
    photo.write_to(&mut png, image::ImageFormat::Png).unwrap();
    let photo = Asset::from_picture("Hero shot", png.into_inner()).unwrap();
    have_changed(&mut shot, |draft| {
        draft.add_asset(photo.clone());
        draft.add_asset(Asset::text("Night sky", "x-shader/x-fragment", SHADER));
        Ok(())
    });
    shot
}

#[test]
fn a_picture_is_chosen() {
    let mut shot = stocked();
    open_box(&mut shot);
    shot.click("sort/Picture");
    // Nothing has changed yet.
    assert_eq!(fill(&mut shot), "#FF0000");
    assert_eq!(shot.label(("paint/face", 0_usize)), "hero-shot");
    assert!(!shot.has("paint/field"));
    shot.click(("paint/face", 0_usize));
    assert_eq!(fill(&mut shot)["paint"], "image");
    assert!(is_on(&mut shot, ("paint/face", 0_usize)));
    assert!(shot.has("paint.fit"));
    // It is cropped on the canvas.
    assert!(shot.hand(|hand| hand.coat().is_some()));
    assert_eq!(
        shot.label("paint/hint"),
        "Drag the picture or its frame on the page to crop it."
    );
}

#[test]
fn a_shader_has_colours_of_its_own() {
    let mut shot = stocked();
    open_box(&mut shot);
    shot.click("sort/Shader");
    shot.click(("paint/face", 0_usize));
    assert_eq!(fill(&mut shot)["paint"], "shader");
    // Its colour opens a box of its own, and the first one stays.
    shot.click("paint.inputs.ink/color");
    assert!(shot.has("paint/field"));
    drag_in(&mut shot, "paint/field", (0.5, 0.5), (0.0, 0.0));
    assert_eq!(fill(&mut shot)["inputs"]["ink"], "#FFFFFF");
    assert!(shot.has("paint.inputs.speed"));
    shot.press("escape");
    assert!(!shot.has("paint/field") && shot.has("paintbox"));
}

#[test]
fn any_colour_of_the_panel_opens_it() {
    let mut shot = painted(&json!("#FF0000"));
    let effects =
        json!({"effects": [{"effect": "shadow", "y": 4, "blur": 9, "color": "#00000040"}]});
    have_changed(&mut shot, |draft| {
        draft.update(&zoba_doc::testing::path("card0001"), &map(&effects))
    });
    shot.click("effects.0.color/color");
    assert!(shot.has("paint/field") && !shot.has("sort/Colour"));
    drag_in(&mut shot, "paint/field", (0.0, 1.0), (1.0, 0.0));
    assert_eq!(shot.keys("card0001")["effects"][0]["color"], "#FF000040");
}

/// Pictures of the box, for somebody to look at.
#[test]
fn what_it_looks_like() {
    let mesh = json!({"paint": "mesh", "columns": 3, "rows": 2, "colors": ["#0B3B2E", "#2F9E80",
        "#8FE3C8", "#14304F", "#3D7BD9", "#F2C14E"]});
    let line = json!({"paint": "linear", "from": [0, 0], "to": [1, 1],
        "stops": [["#0F2E25", 0], ["#2F9E80", 0.55], ["#BFEBDC", 1]]});
    for (wanted, name) in [(Wanted::Dark, "dark"), (Wanted::Light, "light")] {
        let mut shot = Shot::new(wanted, (1280.0, 800.0));
        shot.open("dueo.zob", &dueo());
        let vars = map(
            &json!({"ink": "#17231F", "soft": "#64736D", "mint": "#2F9E80",
            "mist": "#DFF2EC", "paper": "#F4F6F3", "warn": "#C8452F"}),
        );
        have_changed(&mut shot, |draft| draft.set_vars(&vars));
        shot.pick(&["homeduem"]);
        shot.click("fill.0/paint");
        shot.take(&format!("paint-colour-{name}"));
        for (kind, paint) in [("gradient", &line), ("mesh", &mesh)] {
            let keys = map(&json!({"fill": paint}));
            have_changed(&mut shot, |draft| {
                draft.update(&zoba_doc::testing::path("homeduem"), &keys)
            });
            if !shot.has("paintbox") {
                shot.click("fill.0/paint");
            }
            shot.click(("paint/stop", 1_usize));
            shot.take(&format!("paint-{kind}-{name}"));
        }
        shot.press("escape");
    }
}
