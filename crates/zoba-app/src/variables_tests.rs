//
//  Zoba
//  variables_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use gpui_kit::SharedString;
use serde_json::json;
use zoba_doc::testing::{map, path};

use crate::{
    look::Wanted,
    shots::{Shot, dueo},
};

/// The demo with colours that have names, two themes and some comments.
fn demo(wanted: Wanted) -> Shot {
    let mut shot = Shot::new(wanted, (1440.0, 900.0));
    shot.open("dueo.zob", &dueo());
    shot.hand(|hand| {
        hand.edit("Named the colours", |draft| {
            draft.set_axes(&map(&json!({"mode": ["light", "dark"]})))?;
            draft.set_vars(&map(&json!({
                "ink": {"light": "#17231F", "dark": "#F3F8F5", "about": "All words"},
                "soft": {"light": "#64736D", "dark": "#93A59D"},
                "paper": {"light": "#FFFFFF", "dark": "#17231F"},
                "ground": {"light": "#F4F6F3", "dark": "#0E1614"},
                "mint": "#2F9E80",
                "accent": "$mint",
                "gap": 16,
                "round": {"value": 18, "about": "Corners of cards"},
                "currency": {"type": "text", "value": "$"},
                "show cents": true,
            })))
        })
    });
    shot
}

#[test]
fn it_looks_right() {
    for (wanted, name) in [(Wanted::Dark, "dark"), (Wanted::Light, "light")] {
        let mut shot = demo(wanted);
        let place = (180.0, 220.0);
        shot.remark("home1234", place, "You", "Should this say Due or Owed?");
        let words = "The search field is lower than the one on Home.";
        shot.remark("bills123", place, "Claude", words);
        shot.take(&format!("page-{name}"));
        shot.click("more/variables");
        shot.take(&format!("table-{name}"));
        shot.press("escape");
    }
}

#[test]
fn a_comment_looks_right() {
    for (wanted, name) in [(Wanted::Dark, "dark"), (Wanted::Light, "light")] {
        let mut shot = demo(wanted);
        let words = "Should this say Due or Owed?";
        let id = shot.remark("home1234", (180.0, 220.0), "Claude", words);
        let answer = "Due, please. And make the amounts line up on the right.";
        shot.hand(|hand| hand.answer_comment(id, answer, "2026-12-24T09:20:00Z"));
        shot.click(SharedString::from(format!("comment.{id}")));
        shot.write("Both screens?");
        shot.take(&format!("comment-{name}"));
    }
}

/// What the table shows, line by line, as far as the names go.
fn names(shot: &mut Shot) -> Vec<String> {
    let all = shot.doc();
    let all = all.vars().iter().map(|own| own.name.to_string());
    all.collect::<Vec<_>>()
        .into_iter()
        .filter(|name| shot.has(SharedString::from(format!("var.{name}@light"))))
        .collect()
}

#[test]
fn somebody_finds_and_changes_with_the_keyboard() {
    let mut shot = demo(Wanted::Dark);
    shot.click("more/variables");
    assert!(shot.has("find/words") || shot.says("Find a variable"));
    assert_eq!(names(&mut shot).len(), 10);
    shot.write("ground");
    assert_eq!(names(&mut shot), ["ground"]);
    // ⏎ is for what it usually is.
    shot.press("enter");
    shot.write("#FAFAF7");
    shot.press("enter");
    assert_eq!(shot.var("ground")["value"], "#FAFAF7");
    assert_eq!(shot.var("ground")["when"][0]["value"], "#0E1614");
    // Then they look for the next one. What it is for counts as well.
    shot.press("cmd-a");
    shot.write("corners");
    assert_eq!(names(&mut shot), ["round"]);
    shot.press("enter");
    shot.write("22");
    shot.press("enter cmd-a");
    shot.write("cents");
    shot.press("enter");
    assert_eq!(shot.var("show cents")["value"], false);
    assert_eq!(shot.var("round")["value"], 22);
    // Down to the third line, and one up again.
    shot.press("cmd-a backspace down down up enter");
    shot.write("#777777");
    shot.press("enter");
    assert_eq!(shot.var("soft")["value"], "#777777");
    shot.press("escape");
    assert!(!shot.has("var.soft@light"));
}

#[test]
fn a_colour_is_mixed_for_the_dark() {
    let mut shot = demo(Wanted::Dark);
    shot.click("more/variables");
    let dark = |shot: &mut Shot, name: &str| shot.var(name)["when"][0]["value"].clone();
    shot.click("var.ink@dark/color");
    assert!(shot.has("paintbox"));
    shot.click("paint.tint");
    shot.write("#EEF4F0");
    shot.press("enter escape");
    assert!(!shot.has("paintbox") && shot.has("var.ink@dark"));
    assert_eq!(dark(&mut shot, "ink"), "#EEF4F0");
    assert_eq!(shot.var("ink")["value"], "#17231F");
    // One that has nothing of its own there shows what it is in the light.
    assert_eq!(shot.value("var.mint@dark"), shot.value("var.mint@light"));
    shot.click_right("var.mint@dark");
    assert!(!shot.says("The same as light"));
    shot.press("escape");
    shot.click("var.mint@dark/value");
    shot.write("#6FD3B8");
    shot.press("enter");
    assert_eq!(dark(&mut shot, "mint"), "#6FD3B8");
    shot.click_right("var.mint@dark");
    shot.choose("The same as light");
    assert_eq!(shot.var("mint").get("when"), None);
    // The sign of a number can be dragged here as well.
    shot.click("var.gap@light/value");
    shot.press("up up enter");
    assert_eq!(shot.var("gap")["value"], 18);
}

#[test]
fn what_is_new_shows_whatever_somebody_looked_for() {
    let mut shot = demo(Wanted::Dark);
    shot.click("more/variables");
    shot.write("nothing is called this");
    assert!(names(&mut shot).is_empty());
    shot.click("add/variables");
    shot.choose("Colour");
    shot.write("leaf");
    shot.press("enter");
    assert_eq!(shot.var("leaf")["type"], "color");
    assert_eq!(names(&mut shot).len(), 11);
    // Another theme is another column.
    shot.click("axis.mode/value");
    shot.write("light, dark, dim");
    shot.press("enter");
    assert!(shot.has("var.leaf@dim"));
    // Whoever wants to see what uses it needs the canvas.
    shot.hand(|hand| {
        hand.edit("Used it", |draft| {
            draft.update(&path("home1234"), &map(&json!({"fill": "$leaf"})))
        })
    });
    shot.click_right("var.leaf");
    shot.choose("Select what uses it");
    assert_eq!(shot.picked(), ["home1234"]);
    assert!(!shot.has("var.leaf@light"));
    shot.press("right");
    assert_eq!(shot.keys("home1234")["x"], 1);
}
