//
//  Zoba
//  hand_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use proptest::{prelude::*, test_runner::RngSeed};
use serde_json::{Value as Json, json};
use zoba_doc::testing::{PAGE, map, path};
use zoba_file::Key;

use super::*;
use crate::{
    testing::{Table, page},
    tool::{Ready, Shape},
};

const SHIFT: Keys = Keys {
    shift: true,
    alt: false,
    command: false,
    control: false,
    space: false,
};
const ALT: Keys = Keys {
    shift: false,
    alt: true,
    ..SHIFT
};
const COMMAND: Keys = Keys {
    shift: false,
    command: true,
    ..SHIFT
};
const CONTROL: Keys = Keys {
    shift: false,
    control: true,
    ..SHIFT
};
const SPACE: Keys = Keys {
    shift: false,
    space: true,
    ..SHIFT
};

fn rect(id: &str, x: i32, y: i32, w: i32, h: i32) -> Json {
    json!({"id": id, "type": "rect", "x": x, "y": y, "w": w, "h": h, "fill": "#17231F"})
}

/// A screen with a card that has two dots in it, and one dot beside the card.
fn screen() -> Json {
    json!({"id": "screen00", "type": "frame", "w": 400, "h": 400, "fill": "#FFFFFF",
    "children": [
        {"id": "card0000", "type": "frame", "x": 50, "y": 50, "w": 200, "h": 200,
         "fill": "#F6F3EA", "children": [
            rect("dotA0000", 20, 20, 40, 40),
            rect("dotB0000", 120, 20, 40, 40),
        ]},
        rect("dotC0000", 300, 300, 40, 40),
    ]})
}

fn row() -> Json {
    json!({"id": "row00000", "type": "frame", "x": 500, "layout": "row", "gap": 10,
    "padding": 20, "fill": "#FFFFFF", "children": [
        {"id": "one00000", "type": "rect", "w": 40, "h": 40, "fill": "#17231F"},
        {"id": "two00000", "type": "rect", "w": 40, "h": 40, "fill": "#2F9E80"},
        {"id": "three000", "type": "rect", "w": 40, "h": 40, "fill": "#F6F3EA"},
    ]})
}

#[test]
fn clicks_go_deeper_one_step_at_a_time() {
    let mut table = Table::new(&[screen()]);
    table.click((80.0, 80.0));
    assert_eq!(table.picked(), ["card0000"], "what is on the screen");
    table.clicks((80.0, 80.0), 2, Keys::default());
    assert_eq!(table.picked(), ["dotA0000"]);
    // Its neighbours are as deep as it is now.
    table.click((180.0, 80.0));
    assert_eq!(table.picked(), ["dotB0000"]);
    table.click((320.0, 320.0));
    assert_eq!(table.picked(), ["dotC0000"]);
    // Between things, the screen itself.
    table.click((380.0, 20.0));
    assert_eq!(table.picked(), ["screen00"]);
    table.click((500.0, 500.0));
    assert_eq!(table.picked(), [""; 0]);
    table.clicks((80.0, 80.0), 1, COMMAND);
    assert_eq!(table.picked(), ["dotA0000"], "⌘ goes all the way");
    assert!(table.made.is_empty(), "looking changes nothing");
}

#[test]
fn shift_adds_layers_and_takes_them_away() {
    let mut table = Table::new(&[screen()]);
    table.click((60.0, 60.0));
    table.clicks((320.0, 320.0), 1, SHIFT);
    assert_eq!(table.picked(), ["card0000", "dotC0000"]);
    table.clicks((60.0, 60.0), 1, SHIFT);
    assert_eq!(table.picked(), ["dotC0000"]);
    table.clicks((60.0, 60.0), 1, SHIFT);
    // ⇧ beside everything doesn't lose them.
    table.clicks((700.0, 700.0), 1, SHIFT);
    assert_eq!(table.picked(), ["dotC0000", "card0000"]);
    // A plain click on one of several means only that one.
    table.click((60.0, 60.0));
    assert_eq!(table.picked(), ["card0000"]);
}

#[test]
fn a_right_click_picks_what_it_is_about() {
    let mut table = Table::new(&[screen()]);
    table.right_click((60.0, 60.0));
    assert_eq!(table.picked(), ["card0000"]);
    table.pick(&["card0000", "dotC0000"]);
    table.right_click((60.0, 60.0));
    assert_eq!(table.picked(), ["card0000", "dotC0000"], "it is about both");
}

#[test]
fn a_box_picks_everything_in_it() {
    let mut table = Table::new(&[screen(), rect("loose000", 500, 20, 40, 40)]);
    // From beside the screen: things on the page, and screens that fit.
    table.drag((450.0, 10.0), (520.0, 50.0));
    assert_eq!(table.picked(), ["loose000"]);
    table.drag((-20.0, -20.0), (420.0, 420.0));
    assert_eq!(table.picked(), ["screen00"]);
    table.drag((-20.0, -20.0), (300.0, 300.0));
    assert_eq!(table.picked(), [""; 0], "not all of the screen");
    // From the screen itself: what is on it.
    table.drag((20.0, 20.0), (310.0, 310.0));
    assert_eq!(table.picked(), ["card0000", "dotC0000"]);
    table.drag((20.0, 270.0), (320.0, 320.0));
    assert_eq!(table.picked(), ["dotC0000"]);
    table.drag_with((20.0, 20.0), (100.0, 100.0), SHIFT);
    assert_eq!(table.picked(), ["dotC0000", "card0000"]);
}

#[test]
fn the_box_can_be_given_up() {
    let mut table = Table::new(&[screen()]);
    table.pick(&["dotC0000"]);
    table.hand.press(Press {
        at: (20.0, 20.0),
        clicks: 1,
        keys: SHIFT,
        ..Press::default()
    });
    table.hand.drag((100.0, 100.0), SHIFT);
    assert_eq!(table.picked(), ["dotC0000", "card0000"]);
    table.hand.cancel();
    assert_eq!(table.picked(), ["dotC0000"]);
}

#[test]
fn layers_move_with_the_pointer() {
    let mut table = Table::new(&[rect("loose000", 500, 500, 40, 40)]);
    table.drag((510.0, 510.0), (613.4, 527.0));
    assert_eq!(table.place("loose000"), [603.0, 517.0, 40.0, 40.0]);
    assert_eq!(table.made, ["Moved a rectangle"]);
    assert_eq!(table.picked(), ["loose000"]);
    // A little shake is still a click.
    table.drag((610.0, 530.0), (611.0, 531.0));
    assert_eq!(table.made.len(), 1);
    // On one line.
    table.drag_with((610.0, 530.0), (680.0, 540.0), SHIFT);
    assert_eq!(table.place("loose000"), [673.0, 517.0, 40.0, 40.0]);
    table.drag_with((680.0, 530.0), (690.0, 600.0), SHIFT);
    assert_eq!(table.place("loose000"), [673.0, 587.0, 40.0, 40.0]);
}

#[test]
fn what_is_picked_moves_even_from_under_something_else() {
    let mut table = Table::new(&[
        rect("below000", 0, 0, 200, 200),
        rect("above000", 50, 50, 100, 100),
    ]);
    table.pick(&["below000"]);
    table.drag((100.0, 100.0), (400.0, 100.0));
    assert_eq!(table.place("below000"), [300.0, 0.0, 200.0, 200.0]);
    assert_eq!(table.place("above000"), [50.0, 50.0, 100.0, 100.0]);
    // Without moving, the click means what is on top.
    table.click((100.0, 100.0));
    assert_eq!(table.picked(), ["above000"]);
}

#[test]
fn it_catches_on_what_is_beside_it() {
    let mut table = Table::new(&[
        rect("still000", 0, 0, 100, 100),
        rect("loose000", 200, 300, 60, 60),
    ]);
    table.start((210.0, 310.0), (13.0, 310.0), Keys::default());
    assert!(!table.hand.shows.caught.is_empty());
    table.finish((13.0, 310.0), Keys::default());
    assert_eq!(table.place("loose000"), [0.0, 300.0, 60.0, 60.0]);
    assert!(table.hand.shows.caught.is_empty(), "only while it lasts");
    table.drag_with((10.0, 310.0), (14.0, 310.0), CONTROL);
    assert_eq!(table.place("loose000"), [4.0, 300.0, 60.0, 60.0]);
    // Guides count too.
    table.edit(|draft| {
        let guides = json!({"guides": {"x": [500], "y": [711]}});
        draft.update_page(page(), guides.as_object().unwrap())
    });
    table.drag((10.0, 310.0), (503.0, 717.0));
    assert_eq!(table.place("loose000"), [500.0, 711.0, 60.0, 60.0]);
}

#[test]
fn it_goes_into_the_frame_under_the_pointer() {
    let mut table = Table::new(&[screen(), rect("loose000", 500, 20, 40, 40)]);
    table.start((510.0, 30.0), (81.0, 331.0), CONTROL);
    assert_eq!(table.hand.shows.into, Some(path("screen00")));
    table.finish((81.0, 331.0), CONTROL);
    assert_eq!(table.parent("loose000"), "screen00");
    assert_eq!(table.at("loose000"), (71.0, 321.0));
    // Out of it again.
    table.drag_with((81.0, 331.0), (581.0, 331.0), CONTROL);
    assert_eq!(table.parent("loose000"), PAGE);
    assert_eq!(table.at("loose000"), (571.0, 321.0));
    // The space bar keeps it where it is.
    table.start((581.0, 331.0), (331.0, 331.0), CONTROL);
    let held = Keys {
        control: true,
        ..SPACE
    };
    table.finish((331.0, 131.0), held);
    assert_eq!(table.parent("loose000"), PAGE);
    assert_eq!(table.at("loose000"), (321.0, 121.0));
}

#[test]
fn it_looks_the_same_in_a_turned_frame() {
    let turned = json!({"id": "turned00", "type": "frame", "x": 300, "w": 200, "h": 200,
        "rotate": 90, "fill": "#FFFFFF", "children": [rect("mark0000", 5, 5, 10, 10)]});
    let mut table = Table::new(&[turned, rect("loose000", 0, 0, 60, 20)]);
    table.drag_with((10.0, 10.0), (360.0, 60.0), CONTROL);
    assert_eq!(table.parent("loose000"), "turned00");
    assert_eq!(table.at("loose000"), (350.0, 50.0));
    let layer = table.keys("loose000");
    assert_eq!(layer["rotate"], json!(-90));
    table.drag_with((380.0, 60.0), (30.0, 10.0), CONTROL);
    assert_eq!(table.at("loose000"), (0.0, 0.0));
    assert!(!table.keys("loose000").contains_key("rotate"));
}

#[test]
fn in_a_layout_it_takes_its_place_between_others() {
    let mut table = Table::new(&[row(), rect("loose000", 0, 300, 30, 30)]);
    // Over to the other side of the last one.
    table.start((530.0, 40.0), (675.0, 45.0), Keys::default());
    assert_eq!(
        table.order("row00000"),
        ["two00000", "three000", "one00000"]
    );
    assert_eq!(table.hand.shows.ghosts.len(), 1);
    assert!(table.hand.shows.line.is_some());
    assert_eq!(table.hand.shows.into, None, "it is in there already");
    table.finish((675.0, 45.0), Keys::default());
    assert_eq!(
        table.doc_order("row00000"),
        ["two00000", "three000", "one00000"]
    );
    assert_eq!(table.at("one00000"), (620.0, 20.0));
    // Something from outside pushes the others aside.
    table.drag((10.0, 310.0), (565.0, 40.0));
    let all = ["two00000", "loose000", "three000", "one00000"];
    assert_eq!(table.doc_order("row00000"), all);
    assert!(!table.keys("loose000").contains_key("x"));
    // And out again, to where the pointer put it.
    table.drag_with((580.0, 30.0), (100.0, 400.0), CONTROL);
    assert_eq!(table.parent("loose000"), PAGE);
    assert_eq!(table.at("loose000"), (90.0, 390.0));
}

#[test]
fn a_free_layer_stays_free_in_its_layout() {
    let mut row = row();
    row["children"][2]["place"] = json!("free");
    row["children"][2]["pin"] = json!(["right", "top"]);
    row["w"] = json!(400);
    let mut table = Table::new(&[row]);
    assert_eq!(table.at("three000"), (860.0, 0.0));
    table.clicks((880.0, 20.0), 1, COMMAND);
    table.drag((880.0, 20.0), (760.0, 50.0));
    assert_eq!(table.at("three000"), (740.0, 30.0));
    assert_eq!(
        table.doc_order("row00000"),
        ["one00000", "two00000", "three000"]
    );
    assert_eq!(
        table.keys("three000")["x"],
        json!(120),
        "still from the right"
    );
}

#[test]
fn layers_of_different_frames_stay_in_them() {
    let mut table = Table::new(&[screen(), rect("loose000", 500, 20, 40, 40)]);
    table.pick(&["dotA0000", "loose000"]);
    table.drag((80.0, 80.0), (90.0, 180.0));
    assert_eq!(table.at("dotA0000"), (80.0, 170.0));
    assert_eq!(table.at("loose000"), (510.0, 120.0));
    assert_eq!(table.parent("dotA0000"), "card0000");
    assert_eq!(table.made, ["Moved 2 layers"]);
}

#[test]
fn alt_moves_copies() {
    let mut table = Table::new(&[rect("loose000", 0, 0, 40, 40)]);
    table.start((10.0, 10.0), (110.0, 60.0), ALT);
    assert_ne!(table.picked(), ["loose000"]);
    // Letting go of the key moves the layer itself again.
    table.hand.drag((110.0, 60.0), Keys::default());
    assert_eq!(table.picked(), ["loose000"]);
    table.finish((110.0, 60.0), ALT);
    assert_eq!(table.at("loose000"), (0.0, 0.0));
    let copy = table.picked()[0].clone();
    assert_eq!(table.place(&copy), [100.0, 50.0, 40.0, 40.0]);
    assert_eq!(table.made, ["Copied a rectangle"]);
    // Straight down it stays at the same place across.
    table.drag_with((110.0, 60.0), (112.0, 260.0), Keys { shift: true, ..ALT });
    let copy = table.picked()[0].clone();
    assert_eq!(table.at(&copy), (100.0, 250.0));
}

#[test]
fn copies_of_a_component_are_uses_of_it() {
    let button = json!({"id": "button00", "type": "frame", "component": true, "name": "Button",
        "x": 100, "y": 100, "w": 80, "h": 40, "fill": "#17231F",
        "children": [rect("mark0000", 5, 5, 10, 10)]});
    let mut table = Table::new(&[button]);
    table.click((150.0, 120.0));
    table.drag_with((150.0, 120.0), (150.0, 220.0), ALT);
    let copy = table.picked()[0].clone();
    assert_eq!(table.keys(&copy)["type"], json!("use"));
    assert_eq!(table.place(&copy), [100.0, 200.0, 80.0, 40.0]);
    // Parts of a use can't leave it, but copies of them can.
    table.clicks((108.0, 208.0), 2, Keys::default());
    let part = table.picked()[0].clone();
    assert_eq!(part, format!("{copy}/mark0000"));
    table.drag_with((108.0, 208.0), (208.0, 308.0), CONTROL);
    assert_eq!(table.at(&part), (205.0, 305.0));
    assert_eq!(table.picked(), [part.as_str()]);
    table.drag_with(
        (208.0, 308.0),
        (308.0, 308.0),
        Keys {
            control: true,
            ..ALT
        },
    );
    let copy = table.picked()[0].clone();
    assert_eq!(table.parent(&copy), PAGE);
    assert_eq!(table.at(&copy), (305.0, 305.0));
}

#[test]
fn sides_and_corners_follow_the_pointer() {
    let mut table = Table::new(&[rect("loose000", 100, 100, 100, 50)]);
    table.pick(&["loose000"]);
    table.drag((200.0, 150.0), (230.0, 170.0));
    assert_eq!(table.place("loose000"), [100.0, 100.0, 130.0, 70.0]);
    table.drag((100.0, 135.0), (90.4, 300.0));
    assert_eq!(table.place("loose000"), [90.0, 100.0, 140.0, 70.0]);
    table.drag((160.0, 100.0), (0.0, 120.0));
    assert_eq!(table.place("loose000"), [90.0, 120.0, 140.0, 50.0]);
    assert_eq!(table.made.last().unwrap(), "Resized a rectangle");
    // From the middle.
    table.drag_with((230.0, 170.0), (240.0, 175.0), ALT);
    assert_eq!(table.place("loose000"), [80.0, 115.0, 160.0, 60.0]);
    // In proportion.
    table.drag_with((240.0, 175.0), (400.0, 176.0), SHIFT);
    assert_eq!(table.place("loose000"), [80.0, 115.0, 320.0, 120.0]);
    table.drag_with((400.0, 175.0), (240.0, 175.0), SHIFT);
    assert_eq!(table.place("loose000"), [80.0, 145.0, 160.0, 60.0]);
    // It never turns inside out.
    table.drag_with((240.0, 205.0), (0.0, 0.0), CONTROL);
    assert_eq!(table.place("loose000"), [80.0, 145.0, 1.0, 1.0]);
}

#[test]
fn sides_catch_too() {
    let mut table = Table::new(&[
        rect("still000", 0, 0, 307, 50),
        rect("loose000", 100, 100, 100, 50),
    ]);
    table.pick(&["loose000"]);
    table.start((200.0, 125.0), (303.0, 125.0), Keys::default());
    assert_eq!(table.hand.shows.caught.len(), 1);
    table.finish((303.0, 125.0), Keys::default());
    assert_eq!(table.place("loose000"), [100.0, 100.0, 207.0, 50.0]);
    table.drag_with((307.0, 125.0), (303.0, 125.0), CONTROL);
    assert_eq!(table.place("loose000"), [100.0, 100.0, 203.0, 50.0]);
    // Keeping its shape, one side decides.
    table.drag_with((303.0, 150.0), (308.0, 151.0), SHIFT);
    assert_eq!(table.place("loose000"), [100.0, 100.0, 207.0, 51.0]);
}

#[test]
fn a_turned_layer_keeps_the_corner_across() {
    let mut layer = rect("loose000", 100, 100, 100, 100);
    layer["rotate"] = json!(90);
    let mut table = Table::new(&[layer]);
    table.pick(&["loose000"]);
    // Its own bottom right corner is at the bottom left of the page.
    let before = table.corners("loose000");
    assert_eq!(before[2], (100.0, 200.0));
    table.drag((100.0, 200.0), (60.0, 220.0));
    let after = table.corners("loose000");
    assert_eq!(after[0], before[0]);
    assert_eq!(after[2], (60.0, 220.0));
    let layer = table.keys("loose000");
    assert_eq!((&layer["w"], &layer["h"]), (&json!(120), &json!(140)));
}

#[test]
fn sizes_in_a_layout_change_where_they_are() {
    let mut table = Table::new(&[row()]);
    table.pick(&["two00000"]);
    table.drag((610.0, 40.0), (630.0, 40.0));
    let layer = table.keys("two00000");
    assert_eq!(layer["w"], json!(60));
    assert!(!layer.contains_key("x"));
    assert_eq!(table.at("three000"), (640.0, 20.0));
}

#[test]
fn text_gets_wider_and_not_higher() {
    let text = json!({"id": "words000", "type": "text", "x": 0, "y": 0,
        "text": "Somebody has to pay for all of this", "size": 20});
    let mut table = Table::new(&[text]);
    table.pick(&["words000"]);
    let [_, _, w, h] = table.place("words000");
    table.drag((w, h / 2.0), (100.0, h / 2.0));
    let layer = table.keys("words000");
    assert_eq!(layer["w"], json!(100));
    assert!(!layer.contains_key("h"));
    assert!(table.place("words000")[3] > h, "it takes more lines");
    // Twice on the side makes it fit again.
    table.clicks((100.0, h), 2, Keys::default());
    assert!(!table.keys("words000").contains_key("w"));
    assert_eq!(
        table.made.last().unwrap(),
        "Fitted Somebody has to pay for all of this to what is in it"
    );
}

#[test]
fn a_group_stretches_what_is_in_it() {
    let group = json!({"id": "group000", "type": "group", "x": 100, "y": 100, "children": [
        rect("one00000", 0, 0, 50, 50),
        rect("two00000", 50, 50, 50, 50),
        {"id": "words000", "type": "text", "x": 0, "y": 80, "text": "Hi", "size": 10},
        {"id": "inner000", "type": "group", "x": 60, "y": 0, "children": [
            rect("three000", 0, 0, 20, 20),
        ]},
    ]});
    let mut table = Table::new(&[group]);
    table.pick(&["group000"]);
    let words = table.place("words000");
    assert_eq!(table.place("group000"), [100.0, 100.0, 100.0, 100.0]);
    table.drag((200.0, 200.0), (300.0, 150.0));
    assert_eq!(table.place("group000"), [100.0, 100.0, 200.0, 50.0]);
    assert_eq!(table.place("one00000"), [100.0, 100.0, 100.0, 25.0]);
    assert_eq!(table.place("two00000"), [200.0, 125.0, 100.0, 25.0]);
    assert_eq!(table.place("three000"), [220.0, 100.0, 40.0, 10.0]);
    assert_eq!(
        table.place("words000")[2..],
        words[2..],
        "words stay as they are"
    );
}

#[test]
fn several_layers_change_size_together() {
    let mut lying = rect("lying000", 100, 0, 100, 50);
    lying["rotate"] = json!(90);
    let mut table = Table::new(&[rect("one00000", 0, 0, 100, 100), lying]);
    table.pick(&["one00000", "lying000"]);
    // Lying on its side it is 50 wide and 100 high, from 125 to 175.
    table.drag((175.0, 75.0), (350.0, 75.0));
    assert_eq!(table.place("one00000"), [0.0, 0.0, 200.0, 100.0]);
    let layer = table.keys("lying000");
    assert_eq!((&layer["w"], &layer["h"]), (&json!(100), &json!(100)));
    assert_eq!(table.made, ["Resized 2 layers"]);
}

#[test]
fn icons_keep_their_shape() {
    let icon = json!({"id": "icon0000", "type": "icon", "icon": "heart", "x": 0, "y": 0,
        "w": 24, "h": 24});
    let mut table = Table::new(&[icon]);
    table.pick(&["icon0000"]);
    table.zoom(8.0);
    table.drag((24.0 * 8.0, 24.0 * 8.0), (48.0 * 8.0, 30.0 * 8.0));
    assert_eq!(table.place("icon0000"), [0.0, 0.0, 48.0, 48.0]);
}

#[test]
fn layers_turn_about_their_middle() {
    let mut table = Table::new(&[rect("loose000", 100, 100, 100, 100)]);
    table.pick(&["loose000"]);
    // Outside the top right corner, a quarter turn.
    table.start((210.0, 90.0), (210.0, 210.0), Keys::default());
    assert_eq!(table.hand.shows.says.as_deref(), Some("90°"));
    table.finish((210.0, 210.0), Keys::default());
    assert_eq!(table.keys("loose000")["rotate"], json!(90));
    assert_eq!(table.at("loose000"), (100.0, 100.0));
    assert_eq!(table.made, ["Turned a rectangle"]);
    table.drag_with((210.0, 90.0), (225.0, 100.0), SHIFT);
    assert_eq!(table.keys("loose000")["rotate"], json!(105));
}

#[test]
fn several_layers_turn_about_the_middle_of_them_all() {
    let mut table = Table::new(&[
        rect("one00000", 0, 0, 50, 50),
        rect("two00000", 150, 0, 50, 50),
    ]);
    table.pick(&["one00000", "two00000"]);
    table.drag((210.0, 60.0), (65.0, 135.0));
    assert_eq!(table.keys("one00000")["rotate"], json!(90));
    let near = |id: &str, x: f64, y: f64| {
        let (left, top) = table.at(id);
        assert!(
            (left - x).abs() < 0.01 && (top - y).abs() < 0.01,
            "{id}: {left} {top}"
        );
    };
    near("one00000", 75.0, -75.0);
    near("two00000", 75.0, 75.0);
}

#[test]
fn corners_get_rounder() {
    let mut table = Table::new(&[rect("loose000", 0, 0, 200, 100)]);
    table.pick(&["loose000"]);
    table.start((14.0, 14.0), (24.0, 24.0), Keys::default());
    assert_eq!(table.hand.shows.says.as_deref(), Some("Radius 10"));
    table.finish((24.0, 24.0), Keys::default());
    assert_eq!(table.keys("loose000")["radius"], json!(10));
    assert_eq!(table.made, ["Rounded a rectangle"]);
    table.drag_with((200.0 - 14.0, 100.0 - 14.0), (170.0, 70.0), ALT);
    assert_eq!(table.keys("loose000")["radius"], json!([10, 10, 26, 10]));
    table.drag((14.0, 14.0), (150.0, 150.0));
    assert_eq!(
        table.keys("loose000")["radius"],
        json!(50),
        "half its height at most"
    );
}

#[test]
fn it_draws_every_kind_of_layer() {
    let mut table = Table::new(&[]);
    for (shape, what, keys) in [
        (
            Shape::Rect,
            "Drew a rectangle",
            json!({"type": "rect", "w": 80, "h": 60}),
        ),
        (
            Shape::Ellipse,
            "Drew an ellipse",
            json!({"type": "ellipse", "w": 80, "h": 60}),
        ),
        (
            Shape::Polygon,
            "Drew a polygon",
            json!({"type": "polygon", "w": 80, "h": 60}),
        ),
        (
            Shape::Frame,
            "Drew a frame",
            json!({"type": "frame", "w": 80, "h": 60}),
        ),
        (Shape::Text, "Drew text", json!({"type": "text", "w": 80})),
        (Shape::Note, "Drew a note", json!({"type": "note", "w": 80})),
        (
            Shape::Web,
            "Drew a web page",
            json!({"type": "web", "w": 80, "h": 60}),
        ),
        (
            Shape::Line,
            "Drew a line",
            json!({"type": "path", "d": "M0 60L80 0", "w": 80, "h": 60}),
        ),
    ] {
        table.hand.take(Tool::Draw(shape));
        table.drag((100.0, 160.0), (180.0, 100.0));
        assert_eq!(table.made.last().unwrap(), what);
        assert_eq!(table.hand.tool(), &Tool::Move);
        let id = table.picked()[0].clone();
        let layer = table.keys(&id);
        for (name, value) in keys.as_object().unwrap() {
            assert_eq!(&layer[name], value, "{what}: {name}");
        }
        assert_eq!(
            (&layer["x"], &layer["y"]),
            (&json!(100), &json!(100)),
            "{what}"
        );
        table.edit(|draft| draft.remove(&path(&id), zoba_doc::Users::Refuse));
    }
}

#[test]
fn a_click_draws_the_usual_size() {
    let mut table = Table::new(&[row()]);
    table.hand.take(Tool::Draw(Shape::Rect));
    table.click((10.0, 10.0));
    let id = table.picked()[0].clone();
    assert_eq!(table.place(&id), [10.0, 10.0, 100.0, 100.0]);
    // In a layout it takes its place between the others.
    table.hand.take(Tool::Draw(Shape::Ellipse));
    table.click((565.0, 40.0));
    let id = table.picked()[0].clone();
    assert_eq!(table.doc_order("row00000")[1], id);
    assert!(!table.keys(&id).contains_key("x"));
    // Ready things are put about the pointer.
    let layer = zoba_doc::testing::map(&json!({"type": "icon", "icon": "heart"}));
    let ready = Ready::new("Heart", layer, (24.0, 24.0));
    table.hand.take(Tool::Put(Arc::new(ready)));
    table.click((312.0, 512.0));
    let id = table.picked()[0].clone();
    assert_eq!(table.place(&id), [300.0, 500.0, 24.0, 24.0]);
    assert_eq!(table.made.last().unwrap(), "Added Heart");
}

#[test]
fn keys_change_how_it_draws() {
    let mut table = Table::new(&[]);
    let mut draw = |shape, to, keys| {
        table.hand.take(Tool::Draw(shape));
        table.drag_with((100.0, 100.0), to, keys);
        let id = table.picked()[0].clone();
        let place = table.place(&id);
        table.edit(|draft| draft.remove(&path(&id), zoba_doc::Users::Refuse));
        place
    };
    assert_eq!(
        draw(Shape::Rect, (180.0, 130.0), SHIFT),
        [100.0, 100.0, 80.0, 80.0]
    );
    assert_eq!(
        draw(Shape::Rect, (20.0, 130.0), SHIFT),
        [20.0, 100.0, 80.0, 80.0]
    );
    assert_eq!(
        draw(Shape::Rect, (180.0, 130.0), ALT),
        [20.0, 70.0, 160.0, 60.0]
    );
    assert_eq!(
        draw(Shape::Line, (180.0, 104.0), SHIFT),
        [100.0, 100.0, 80.0, 0.0]
    );
    assert_eq!(draw(Shape::Line, (180.0, 170.0), SHIFT)[2..], [75.0, 75.0]);
}

#[test]
fn a_frame_drawn_around_layers_takes_them_in() {
    let mut table = Table::new(&[
        rect("in000000", 100, 100, 40, 40),
        rect("out00000", 180, 100, 40, 40),
    ]);
    table.hand.take(Tool::Draw(Shape::Frame));
    table.drag((60.0, 60.0), (200.0, 160.0));
    let frame = table.picked()[0].clone();
    assert_eq!(table.parent("in000000"), frame);
    assert_eq!(table.at("in000000"), (100.0, 100.0));
    assert_eq!(table.parent("out00000"), PAGE);
}

#[test]
fn comments_are_left_where_one_clicks() {
    let mut table = Table::new(&[screen()]);
    let mut comment = |at| {
        table.hand.take(Tool::Comment);
        table.click(at);
        assert_eq!(table.hand.tool(), &Tool::Move);
        table.comments.pop().unwrap()
    };
    assert_eq!(comment((75.0, 80.0)), ("dotA0000".into(), 5.0, 10.0));
    assert_eq!(comment((700.0, 80.0)), (PAGE.into(), 700.0, 80.0));
}

#[test]
fn the_page_moves_and_grows() {
    let mut table = Table::new(&[screen()]);
    let hand = &mut table.hand;
    hand.scroll((30.0, 40.0));
    assert_eq!((hand.camera().x, hand.camera().y), (30.0, 40.0));
    hand.zoom(2.0, (0.0, 0.0));
    assert_eq!(hand.camera().zoom, 2.0);
    assert_eq!((hand.camera().x, hand.camera().y), (30.0, 40.0));
    hand.zoom_to(1.0);
    assert_eq!(hand.camera().zoom, 1.0);
    hand.show_all();
    let seen = hand.camera().seen((1000.0, 800.0));
    assert_eq!(seen.center(), (200.0, 200.0));
    table.pick(&["dotC0000"]);
    table.hand.show_picked();
    assert_eq!(
        table.hand.camera().seen((1000.0, 800.0)).center(),
        (320.0, 320.0)
    );
    table.hand.look_from(Camera::default());
    table.hand.take(Tool::Hand);
    table.drag((100.0, 100.0), (150.0, 90.0));
    assert_eq!(
        (table.hand.camera().x, table.hand.camera().y),
        (-50.0, 10.0)
    );
    table.hand.bring_into_view(&path("screen00"));
    table.hand.pick(Vec::new());
    table.hand.show_picked();
    assert!(table.made.is_empty());
    let mut empty = Table::new(&[]);
    empty.hand.show_all();
    assert_eq!(empty.hand.camera(), Camera::default());
}

#[test]
fn something_high_is_shown_from_its_top() {
    let site = |id: &str, x: i32, w: i32, h: i32| json!({"id": id, "type": "frame", "x": x, "y": 100, "w": w, "h": h, "fill": "#FFFFFF"});
    let mut table = Table::new(&[
        site("site0000", 0, 1760, 20_000),
        site("phone000", 1900, 402, 9000),
        site("small000", 3000, 300, 200),
    ]);
    let size = (1000.0, 800.0);
    table.pick(&["site0000"]);
    table.hand.show_tops();
    let seen = table.hand.camera().seen(size);
    // Half as large, with the usual space at the sides and above.
    assert_eq!(table.hand.camera().zoom, 0.5);
    assert_eq!((seen.x, seen.y), (-120.0, -20.0));
    // Never larger than it is.
    table.pick(&["phone000"]);
    table.hand.show_tops();
    let camera = table.hand.camera();
    assert_eq!((camera.zoom, camera.y), (1.0, 40.0));
    assert_eq!(camera.seen(size).center().0, 2101.0);
    // What fits is in the middle.
    table.pick(&["small000"]);
    table.hand.show_tops();
    let small = table.hand.camera().seen(size);
    assert_eq!(small.center(), (3150.0, 200.0));
    // Without anything selected, nobody goes anywhere.
    table.hand.pick(Vec::new());
    table.hand.show_tops();
    assert_eq!(table.hand.camera().seen(size), small);
}

#[test]
fn what_is_dragged_stays_with_the_pointer_when_the_page_moves() {
    let mut table = Table::new(&[rect("loose000", 0, 0, 40, 40)]);
    table.start((10.0, 10.0), (110.0, 110.0), CONTROL);
    table.hand.scroll((300.0, 0.0));
    table.finish((110.0, 110.0), CONTROL);
    assert_eq!(table.at("loose000"), (400.0, 100.0));
}

#[test]
fn giving_up_changes_nothing() {
    let mut table = Table::new(&[screen()]);
    table.pick(&["dotC0000"]);
    table.start((320.0, 320.0), (100.0, 100.0), ALT);
    assert!(table.hand.is_busy());
    table.hand.cancel();
    assert!(!table.hand.is_busy());
    assert_eq!(table.picked(), ["dotC0000"]);
    assert_eq!(table.at("dotC0000"), (300.0, 300.0));
    assert!(table.hand.deeds().is_empty());
}

#[test]
fn others_can_change_the_design_meanwhile() {
    let mut table = Table::new(&[
        rect("one00000", 0, 0, 40, 40),
        rect("two00000", 200, 0, 40, 40),
    ]);
    table.start((10.0, 10.0), (110.0, 310.0), CONTROL);
    table.edit(|draft| {
        let keys = json!({"y": 77});
        draft.update(&path("two00000"), keys.as_object().unwrap())
    });
    // It still shows what the hand does.
    assert_eq!(table.at("one00000"), (100.0, 300.0));
    table.finish((110.0, 310.0), CONTROL);
    let keys = table.keys("two00000");
    assert_eq!(keys["y"], json!(77));
    assert_eq!(table.at("one00000"), (100.0, 300.0));
    assert_eq!(table.at("two00000"), (200.0, 77.0));
}

#[test]
fn it_lets_go_of_layers_that_are_gone() {
    let mut table = Table::new(&[screen()]);
    table.pick(&["dotA0000", "dotC0000"]);
    table.hand.point((80.0, 80.0), COMMAND);
    assert_eq!(table.hand.hovered(), Some(&path("dotA0000")));
    table.edit(|draft| draft.remove(&path("dotA0000"), zoba_doc::Users::Refuse));
    assert_eq!(table.picked(), ["dotC0000"]);
    assert_eq!(table.hand.hovered(), None);
    table.hand.pick(vec![path("dotC0000"), path("n0where1")]);
    assert_eq!(table.picked(), ["dotC0000"]);
}

#[test]
fn it_turns_to_other_pages() {
    let mut table = Table::new(&[screen()]);
    let mut other = page();
    table.edit(|draft| {
        other = draft.add_page("Other", None);
        Ok(())
    });
    table.pick(&["dotC0000"]);
    table.hand.turn_to(other);
    assert_eq!(table.hand.page(), other);
    assert_eq!(table.picked(), [""; 0]);
    table.hand.turn_to("n0where1".parse().unwrap());
    assert_eq!(table.hand.page(), other);
    table.edit(|draft| draft.remove_page(other, zoba_doc::Users::Refuse));
    assert_eq!(table.hand.page(), page(), "that page is gone");
}

#[test]
fn it_points_at_what_a_click_would_pick() {
    let mut table = Table::new(&[screen()]);
    table.hand.point((80.0, 80.0), Keys::default());
    assert_eq!(table.hand.hovered(), Some(&path("card0000")));
    table.hand.leave();
    assert_eq!(table.hand.hovered(), None);
    table.hand.point_at(Some(path("dotC0000")));
    assert_eq!(table.hand.hovered(), Some(&path("dotC0000")));
    table.hand.take(Tool::Draw(Shape::Rect));
    table.hand.point((80.0, 80.0), Keys::default());
    assert_eq!(table.hand.hovered(), None, "a new layer goes over it");
    assert!(format!("{:?}", table.hand).contains("Draw(Rect)"));
}

#[test]
fn locked_layers_stay_where_they_are() {
    let mut layer = rect("loose000", 0, 0, 40, 40);
    layer["locked"] = json!(true);
    let mut table = Table::new(&[layer]);
    table.drag((10.0, 10.0), (110.0, 110.0));
    assert_eq!(table.at("loose000"), (0.0, 0.0));
    assert!(table.made.is_empty());
    let doc = &table.doc;
    assert!(
        doc.layer("loose000".parse().unwrap())
            .unwrap()
            .is_on(Key::Locked)
    );
}

/// A page with one of everything that is dragged in its own way.
fn everything() -> Vec<Json> {
    let mut turned = rect("turned00", 40, 300, 60, 30);
    turned["rotate"] = json!(30);
    let mut mirrored = json!({"id": "mirror00", "type": "frame", "x": 480, "y": 200, "w": 160,
        "h": 120, "flip": "x", "rotate": 20, "fill": "#FFFFFF", "children": [
            rect("inmirror", 10, 10, 30, 30)]});
    mirrored["children"][0]["pin"] = json!(["right", "bottom"]);
    vec![
        screen(),
        row(),
        turned,
        mirrored,
        json!({"id": "button00", "type": "frame", "component": true, "x": 0, "y": 480, "w": 80,
            "h": 40, "fill": "#17231F", "children": [
                rect("mark0000", 5, 5, 10, 10),
                {"id": "slot0000", "type": "frame", "slot": true, "x": 40, "w": 40, "h": 40}]}),
        json!({"id": "use00000", "type": "use", "of": "button00", "x": 200, "y": 480}),
        json!({"id": "group000", "type": "group", "x": 400, "y": 480, "children": [
            rect("one0000G", 0, 0, 40, 40),
            {"id": "words000", "type": "text", "x": 60, "y": 60, "text": "Hello", "size": 16}]}),
        json!({"id": "grid0000", "type": "frame", "x": 600, "y": 420, "w": 200, "layout": "grid",
            "columns": 3, "gap": 8, "fill": "#FFFFFF", "children": [
                {"id": "cellA000", "type": "rect", "h": 30, "w": "fill", "fill": "#17231F"},
                {"id": "cellB000", "type": "rect", "h": 30, "w": "fill", "fill": "#17231F"},
                {"id": "cellC000", "type": "icon", "icon": "heart"}]}),
    ]
}

#[derive(Clone, Debug)]
enum Gesture {
    Click((f64, f64), usize, Keys),
    Drag((f64, f64), Vec<(f64, f64)>, Vec<Keys>),
    /// Somebody else changes something while a drag goes on.
    Meanwhile((f64, f64), (f64, f64), Keys),
    GiveUp((f64, f64), (f64, f64), Keys),
    Take(usize),
    Look(f64, (f64, f64)),
}

fn spot() -> impl Strategy<Value = (f64, f64)> {
    ((-20_i32..820), (-20_i32..620)).prop_map(|(x, y)| (f64::from(x), f64::from(y)))
}

fn keys() -> impl Strategy<Value = Keys> {
    let held = |weight| prop::bool::weighted(weight);
    (held(0.2), held(0.2), held(0.15), held(0.2), held(0.1)).prop_map(
        |(shift, alt, command, control, space)| Keys {
            shift,
            alt,
            command,
            control,
            space,
        },
    )
}

fn gesture() -> impl Strategy<Value = Gesture> {
    prop_oneof![
        4 => (spot(), 1_usize..3, keys())
            .prop_map(|(at, clicks, keys)| Gesture::Click(at, clicks, keys)),
        6 => (spot(), prop::collection::vec(spot(), 1..4), prop::collection::vec(keys(), 4))
            .prop_map(|(from, to, keys)| Gesture::Drag(from, to, keys)),
        1 => (spot(), spot(), keys())
            .prop_map(|(from, to, keys)| Gesture::Meanwhile(from, to, keys)),
        1 => (spot(), spot(), keys())
            .prop_map(|(from, to, keys)| Gesture::GiveUp(from, to, keys)),
        1 => (0_usize..10).prop_map(Gesture::Take),
        1 => (0.5_f64..3.0, spot()).prop_map(|(zoom, at)| Gesture::Look(zoom, at)),
    ]
}

fn tool(at: usize) -> Tool {
    let shapes = [
        Shape::Frame,
        Shape::Rect,
        Shape::Ellipse,
        Shape::Polygon,
        Shape::Line,
        Shape::Text,
        Shape::Note,
        Shape::Web,
    ];
    shapes
        .get(at)
        .map_or(Tool::Comment, |shape| Tool::Draw(*shape))
}

fn saved(doc: &Document) -> String {
    zoba_file::write(&doc.to_file(|_| true))
}

impl Table {
    fn play(&mut self, gesture: &Gesture) {
        match gesture {
            Gesture::Click(at, clicks, keys) => self.clicks(*at, *clicks, *keys),
            Gesture::Drag(from, to, keys) => {
                self.hand.point(*from, keys[0]);
                self.hand.press(Press {
                    at: *from,
                    clicks: 1,
                    keys: keys[0],
                    ..Press::default()
                });
                for (to, keys) in to.iter().zip(&keys[1..]) {
                    self.hand.drag(*to, *keys);
                }
                self.finish(*to.last().unwrap(), keys[to.len()]);
            }
            Gesture::Meanwhile(from, to, keys) => {
                self.start(*from, *to, *keys);
                self.edit(|draft| {
                    let keys = json!({"fill": "#7A5CFF"});
                    let own = path("card0000");
                    if draft.doc().layer(own.first()).is_some() {
                        draft.update(&own, keys.as_object().unwrap())?;
                    }
                    Ok(())
                });
                self.finish(*to, *keys);
            }
            Gesture::GiveUp(from, to, keys) => {
                let before = (saved(&self.doc), self.picked());
                self.hand.point(*from, *keys);
                let tool = self.hand.tool().clone();
                self.start(*from, *to, *keys);
                self.hand.cancel();
                self.take_in();
                assert_eq!(saved(&self.doc), before.0);
                if tool != Tool::Comment {
                    self.hand.take(Tool::Move);
                }
            }
            Gesture::Take(at) => self.hand.take(tool(*at)),
            Gesture::Look(zoom, at) => {
                self.hand.look_from(Camera::default());
                self.hand.zoom(*zoom, *at);
            }
        }
    }
}

#[test]
fn a_page_seen_in_another_theme_is_changed_as_the_design_it_is() {
    let mut table = Table::new(&[rect("box00000", 10, 10, 40, 40)]);
    table.edit(|draft| {
        draft.set_axes(&map(&json!({"mode": ["light", "dark"]})))?;
        draft.set_vars(&map(
            &json!({"paper": {"light": "#FFFFFF", "dark": "#111111"}}),
        ))
    });
    let dark = zoba_file::Theme([("mode".into(), "dark".into())].into());
    table.hand.see_in(dark.clone());
    assert_eq!(table.hand.view().theme(), &dark);
    table.drag((30.0, 30.0), (60.0, 30.0));
    assert_eq!(table.at("box00000"), (40.0, 10.0));
    let axes = table.doc.axes();
    assert_eq!(&*axes[0].values[0], "light", "the first is still the first");
    assert_eq!(table.hand.view().theme(), &dark, "it is still seen in it");
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 60,
        rng_seed: RngSeed::Fixed(24),
        ..ProptestConfig::default()
    })]

    /// Whatever somebody does, what they see afterwards is what is in the
    /// design, and the design can be saved and opened again.
    #[test]
    fn what_one_sees_is_what_one_gets(gestures in prop::collection::vec(gesture(), 1..12)) {
        let mut table = Table::new(&everything());
        for gesture in &gestures {
            table.play(gesture);
            prop_assert!(!table.hand.is_busy());
            let shown = saved(table.hand.view().doc());
            let there = saved(&table.doc);
            prop_assert_eq!(&shown, &there, "after {:?}", gesture);
            let again = Document::from_file(zoba_file::read(&there).unwrap().file);
            prop_assert_eq!(saved(&again), there);
            for own in table.hand.picked() {
                prop_assert!(Draft::new(&table.doc).part(own).is_ok());
            }
        }
    }

    /// Something that moves on a page or in a frame is under the same spot of
    /// the pointer afterwards, whatever it is in and however that is turned.
    #[test]
    fn it_stays_under_the_pointer(
        which in prop::sample::select(vec!["dotA0000", "dotC0000", "turned00", "inmirror",
            "group000", "use00000", "one0000G", "mirror00"]),
        to in spot(),
    ) {
        let mut table = Table::new(&everything());
        table.pick(&[which]);
        let frame = table.hand.frame().unwrap();
        let from = frame.center();
        prop_assume!(table.hand.hold_at(from).is_none());
        prop_assume!((to.0 - from.0).hypot(to.1 - from.1) > 5.0);
        table.start(from, to, CONTROL);
        let flows = table.hand.shows.line.is_some() || !table.hand.shows.ghosts.is_empty();
        table.finish(to, CONTROL);
        let now = table.hand.frame().unwrap();
        prop_assert!((now.w - frame.w).abs() < 0.01 && (now.h - frame.h).abs() < 0.01);
        let turned = crate::drag::upright(now.angle() - frame.angle()).abs();
        prop_assert!(turned < 0.01, "it turned by {}", turned);
        prop_assert_eq!(now.way.is_mirrored(), frame.way.is_mirrored());
        if !flows {
            let (x, y) = now.center();
            prop_assert!((x - to.0).abs() < 0.01 && (y - to.1).abs() < 0.01, "{x} {y}");
        }
    }
}
