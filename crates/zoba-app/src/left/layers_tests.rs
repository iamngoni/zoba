//
//  Zoba
//  layers_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use gpui_kit::{Modifiers, point, px};
use serde_json::json;
use zoba_doc::testing::path;

use crate::{
    shots::{Shot, dueo},
    testing::rect,
};

/// The names in the list, with a space for each step in.
fn names(shot: &mut Shot) -> Vec<String> {
    shot.with(|shell, _, cx| {
        let layers = shell.read(cx).layers().clone();
        let rows = layers.read(cx).rows().iter();
        rows.map(|row| format!("{}{}", " ".repeat(row.depth), row.name))
            .collect()
    })
}

fn three() -> Shot {
    Shot::with_design(&[json!({"id": "box00000", "type": "frame", "name": "Box",
    "w": 300, "h": 300, "children": [
        {"id": "one00000", "type": "rect", "name": "One", "w": 50, "h": 50},
        {"id": "two00000", "type": "rect", "name": "Two", "w": 50, "h": 50, "x": 60},
        {"id": "in000000", "type": "frame", "name": "Inner", "w": 90, "h": 90, "y": 60},
    ]})])
}

#[test]
fn rows_open_and_close() {
    let mut shot = three();
    assert_eq!(names(&mut shot), ["Box"]);
    shot.hover("row/box00000");
    shot.click("row/box00000/open");
    // The one in front comes first.
    assert_eq!(names(&mut shot), ["Box", " Inner", " Two", " One"]);
    shot.hover("row/box00000");
    shot.click("row/box00000/open");
    assert_eq!(names(&mut shot), ["Box"]);
    // What is selected can always be seen.
    shot.pick(&["two00000"]);
    assert_eq!(names(&mut shot).len(), 4);
    assert_eq!(shot.find("row/two00000").selected(), Some(true));
}

#[test]
fn clicks_select_one_more_or_all_between() {
    let mut shot = three();
    shot.pick(&["in000000"]);
    shot.click("row/two00000");
    assert_eq!(shot.picked(), ["two00000"]);
    shot.click_with("row/in000000", crate::testing::COMMAND);
    assert_eq!(shot.picked(), ["two00000", "in000000"]);
    shot.click_with("row/two00000", crate::testing::COMMAND);
    assert_eq!(shot.picked(), ["in000000"]);
    shot.click("row/in000000");
    shot.click_with("row/one00000", Modifiers::shift());
    assert_eq!(shot.picked(), ["in000000", "two00000", "one00000"]);
    shot.hover("row/two00000");
    let over = shot.hand(|hand| hand.hovered().cloned());
    assert_eq!(over, Some(path("two00000")));
}

#[test]
fn a_layer_gets_another_name() {
    let mut shot = three();
    shot.click_twice("row/box00000");
    shot.write("Card");
    shot.press("enter");
    assert_eq!(shot.keys("box00000")["name"], json!("Card"));
    assert_eq!(names(&mut shot), ["Card"]);
    // From the keyboard, and left as it was.
    shot.pick(&["one00000"]);
    shot.press("cmd-r");
    shot.write("Nothing");
    shot.press("escape");
    assert_eq!(shot.keys("one00000")["name"], json!("One"));
}

#[test]
fn a_layer_is_hidden_and_locked_from_the_list() {
    let mut shot = three();
    shot.pick(&["one00000"]);
    shot.hover("row/two00000");
    shot.click("row/two00000/eye-off");
    assert_eq!(shot.keys("two00000")["hidden"], json!(true));
    shot.hover("row/two00000");
    shot.click("row/two00000/lock");
    assert_eq!(shot.keys("two00000")["locked"], json!(true));
    assert_eq!(shot.picked(), ["one00000"], "that stays as it is");
    shot.hover("row/two00000");
    shot.click("row/two00000/eye-off");
    assert_eq!(shot.keys("two00000").get("hidden"), None);
}

#[test]
fn rows_are_dragged_to_another_place() {
    let mut shot = three();
    shot.pick(&["one00000"]);
    let place = |shot: &mut Shot, id: &str, part: f32| {
        let own = shot.place(format!("row/{id}"));
        point(own.left() + px(80.0), own.top() + own.size.height * part)
    };
    // Into a frame.
    let (from, to) = (
        place(&mut shot, "one00000", 0.5),
        place(&mut shot, "in000000", 0.5),
    );
    shot.drag(from, to, Modifiers::default());
    assert_eq!(shot.keys("one00000")["in"], json!("in000000"));
    // And out again, to the front of the outer one.
    let (from, to) = (
        place(&mut shot, "one00000", 0.5),
        place(&mut shot, "in000000", 0.1),
    );
    shot.drag(from, to, Modifiers::default());
    assert_eq!(shot.keys("one00000")["in"], json!("box00000"));
    assert_eq!(names(&mut shot)[1..3], [" One", " Inner"]);
    // Nothing goes into itself.
    let (from, to) = (
        place(&mut shot, "box00000", 0.5),
        place(&mut shot, "in000000", 0.5),
    );
    shot.drag(from, to, Modifiers::default());
    assert_eq!(names(&mut shot)[0], "Box");
}

#[test]
fn a_layer_is_found_by_its_name() {
    let mut shot = Shot::with_design(&dueo());
    shot.click("find");
    shot.write("wi");
    let found = names(&mut shot);
    assert!(found.iter().any(|name| name.trim() == "Wi-Fi"), "{found:?}");
    assert!(!found.iter().any(|name| name.trim() == "School fees"));
    // A click selects it, and what was found stays for the next one.
    shot.click("row/billwifi");
    assert_eq!(shot.picked(), ["billwifi"]);
    assert_eq!(names(&mut shot), found);
    assert_eq!(shot.value("find/words"), "wi");
    shot.click("find/words");
    shot.press("cmd-a");
    shot.write("school");
    shot.press("enter");
    assert_eq!(shot.picked(), ["billscho"]);
    // All of them are there again.
    assert!(names(&mut shot).iter().any(|name| name == "Home"));
    shot.press("cmd-f");
    shot.write("nothing like it");
    assert!(names(&mut shot).is_empty());
    shot.click("find/close");
    assert!(names(&mut shot).iter().any(|name| name == "Home"));
    assert_eq!(shot.picked(), ["billscho"]);
}

#[test]
fn the_menu_of_a_row_is_about_that_row() {
    let mut shot = three();
    shot.pick(&["one00000"]);
    shot.click_right("row/two00000");
    assert_eq!(shot.picked(), ["two00000"]);
    shot.choose("Duplicate");
    let count = shot.hand(|hand| hand.view().doc().layers().count());
    assert_eq!(count, 5);
    shot.press("cmd-z");
    shot.click_right("row/two00000");
    shot.choose("Rename");
    shot.write("Second");
    shot.press("enter");
    assert_eq!(shot.keys("two00000")["name"], json!("Second"));
}

#[test]
fn a_long_list_follows_what_is_selected() {
    let all: Vec<_> = (0..80)
        .map(|at| {
            rect(
                &format!("lay000{at:02}"),
                f64::from(at) * 60.0,
                0.0,
                50.0,
                50.0,
            )
        })
        .collect();
    let mut shot = Shot::with_design(&all);
    assert!(!shot.has("row/lay00070"));
    shot.pick(&["lay00070"]);
    assert!(shot.has("row/lay00070"));
}
