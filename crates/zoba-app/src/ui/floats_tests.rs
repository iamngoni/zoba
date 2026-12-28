//
//  Zoba
//  floats_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use gpui_kit::{
    Bounds, point, px, size,
    test::{TestEventExt as _, TestQueryExt as _},
};
use serde_json::json;

use super::*;
use crate::{
    shots::Shot,
    testing::{rect, spot},
    ui::ask::{Question, ask},
};

fn one() -> Shot {
    let mut shot = Shot::with_design(&[rect("one00000", 0.0, 0.0, 50.0, 50.0)]);
    shot.pick(&["one00000"]);
    shot
}

fn has(shot: &mut Shot, key: &str) -> bool {
    shot.with(|shell, _, cx| shell.read(cx).floats().read(cx).has(key))
}

fn question(shot: &mut Shot, place: Place) {
    shot.with(|shell, window, cx| {
        let floats = shell.read(cx).floats().clone();
        let board = shell.read(cx).board().cloned().unwrap();
        let question = Question {
            title: "A name".into(),
            words: "Old".into(),
            hint: "Name".into(),
            yes: "Rename".into(),
            ..Question::default()
        };
        ask(&floats, place, question, window, cx, move |name, _, cx| {
            board.update(cx, |board, cx| {
                board.with(cx, |hand| {
                    hand.name(&zoba_doc::testing::path("one00000"), &name);
                });
            });
        });
    });
}

#[test]
fn a_question_is_answered_or_left() {
    let mut shot = one();
    question(&mut shot, Place::Middle);
    assert!(has(&mut shot, "ask"));
    shot.write("New");
    shot.press("enter");
    assert!(!has(&mut shot, "ask"));
    assert_eq!(shot.keys("one00000")["name"], json!("New"));
    // The canvas has the keyboard again.
    shot.press("right");
    assert_eq!(shot.keys("one00000")["x"], json!(1));
    question(&mut shot, Place::At(spot(200.0, 200.0)));
    shot.write("Another");
    shot.press("escape");
    assert!(!has(&mut shot, "ask"));
    assert_eq!(shot.keys("one00000")["name"], json!("New"));
    // The button does the same as ⏎, and nothing isn't an answer.
    question(&mut shot, Place::At(spot(200.0, 200.0)));
    shot.press("cmd-a backspace enter");
    assert!(has(&mut shot, "ask"));
    shot.write("Third");
    shot.click("answer");
    assert_eq!(shot.keys("one00000")["name"], json!("Third"));
}

#[test]
fn what_is_chosen_in_a_menu_can_ask_for_more() {
    let mut shot = one();
    shot.click_right("fill.0");
    shot.choose("Make a variable of it…");
    assert!(has(&mut shot, "ask") && !has(&mut shot, "links"));
    shot.write("mint");
    shot.press("enter");
    assert!(!has(&mut shot, "ask"));
    assert_eq!(shot.keys("one00000")["fill"], json!("$mint"));
    // The keyboard is back where it was before the menu.
    shot.press("right");
    assert_eq!(shot.keys("one00000")["x"], json!(1));
}

#[test]
fn a_press_beside_it_closes_it() {
    let mut shot = one();
    let own = Bounds::new(point(px(600.0), px(300.0)), size(px(40.0), px(20.0)));
    for place in [
        Place::At(spot(600.0, 300.0)),
        Place::Under(own),
        Place::UnderRight(own),
        Place::Over(own),
        Place::LeftOf(own),
        Place::Middle,
    ] {
        question(&mut shot, place);
        shot.click_at(spot(300.0, 850.0));
        assert!(!has(&mut shot, "ask"), "{place:?}");
    }
}

/// As in every other program: somebody who clicks beside a menu has changed
/// their mind, and doesn't want what is under it.
#[test]
fn a_press_beside_a_menu_does_nothing_else() {
    let mut shot = Shot::with_design(&[
        rect("one00000", 0.0, 0.0, 50.0, 50.0),
        rect("two00000", 200.0, 0.0, 50.0, 50.0),
    ]);
    shot.pick(&["one00000"]);
    let [one, two] = [25.0, 225.0].map(|x| {
        let at = shot.hand(|hand| hand.camera().canvas((x, 25.0)));
        shot.on_canvas(at)
    });
    shot.click("zoom");
    shot.click_at(two);
    assert!(!has(&mut shot, "zoom"));
    assert_eq!(shot.picked(), ["one00000"]);
    shot.click_at(two);
    assert_eq!(shot.picked(), ["two00000"]);
    // With the other button, that is where the next one is wanted.
    let right = |shot: &mut Shot, at| {
        shot.window(|window, cx| {
            window.pointer_move(at, None, cx);
            window.pointer_down(at, MouseButton::Right, cx);
            window.pointer_up(at, MouseButton::Right, cx);
        });
    };
    right(&mut shot, two);
    assert!(has(&mut shot, "canvas"));
    right(&mut shot, one);
    assert!(has(&mut shot, "canvas"));
    assert_eq!(shot.picked(), ["one00000"]);
    let first = shot.window(|window, _| window.find_all_by_role(Role::MenuItem).remove(0));
    assert!(first.bounds().origin.x < two.x, "it is about the first one");
    shot.press("escape");
    assert!(!has(&mut shot, "canvas"));
}

#[test]
fn a_second_press_on_what_opened_a_menu_closes_it() {
    let mut shot = one();
    shot.click("zoom");
    assert!(has(&mut shot, "zoom"));
    shot.click("zoom");
    assert!(!has(&mut shot, "zoom"));
    shot.click("zoom");
    shot.choose("200%");
    assert!((shot.hand(|hand| hand.camera().zoom) - 2.0).abs() < 1e-9);
    // Going to another tab closes what is open.
    shot.click("zoom");
    shot.open("other.zob", &[]);
    assert!(!has(&mut shot, "zoom"));
}
