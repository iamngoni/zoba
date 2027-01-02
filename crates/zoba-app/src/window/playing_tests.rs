//
//  Zoba
//  playing_tests.rs
//
//  Created by Ngonidzashe Mangudya on 31/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for playing a page in the window.

use serde_json::{Value as Json, json};

use super::*;
use crate::{
    shots::Shot,
    testing::{claude, edit, rect},
};

fn slide(id: &str, x: i32, h: i32) -> Json {
    json!({"id": id, "type": "frame", "x": x, "w": 1600, "h": h, "children": [
        {"id": id.replace("slide", "words"), "type": "text", "text": "Rent"},
    ]})
}

fn deck() -> Shot {
    Shot::with_design(&[
        slide("slide001", 0, 900),
        slide("slide002", 2000, 4000),
        slide("slide003", 4000, 900),
    ])
}

/// Which screen is shown, when one is.
fn now(shot: &mut Shot) -> Option<String> {
    let board = shot.board();
    shot.with(|_, _, cx| {
        let play = board.read(cx).playing();
        play.map(|play| play.now().to_string())
    })
}

fn is_large(shot: &mut Shot) -> bool {
    shot.with(|_, window, _| window.is_fullscreen())
}

#[test]
fn a_page_is_played_from_the_strip_and_the_keyboard() {
    let mut shot = deck();
    shot.click("play/begin");
    assert_eq!(now(&mut shot).as_deref(), Some("slide001"));
    // Nothing else is there, and the panels come back afterwards.
    for own in ["tab/home", "add/page", "export", "tool/Move"] {
        assert!(!shot.has(own), "{own}");
    }
    shot.press("escape");
    assert_eq!(now(&mut shot), None);
    assert!(shot.has("add/page") && shot.has("export"));
    // It begins where somebody is, however deep that lies.
    shot.pick(&["words003"]);
    shot.press("cmd-alt-enter");
    assert_eq!(now(&mut shot).as_deref(), Some("slide003"));
    shot.press("cmd-alt-enter");
    assert_eq!(now(&mut shot), None);
    assert_eq!(shot.picked(), ["words003"]);
}

#[test]
fn keys_go_from_screen_to_screen() {
    let mut shot = deck();
    shot.press("cmd-alt-enter");
    let mut after = |key: &str| {
        shot.press(key);
        now(&mut shot).unwrap()
    };
    assert_eq!(after("right"), "slide002");
    // A long one is read to its end first.
    assert_eq!(after("space"), "slide002");
    assert_eq!(after("up"), "slide002");
    assert_eq!(after("up"), "slide001");
    assert_eq!(after("end"), "slide003");
    assert_eq!(after("backspace"), "slide001");
    assert_eq!(after("enter"), "slide002");
    assert_eq!(after("left"), "slide001");
    assert_eq!(after("home"), "slide001");
}

#[test]
fn the_bar_does_the_same() {
    let mut shot = deck();
    shot.press("cmd-alt-enter");
    assert_eq!(shot.label("play/place"), "1 of 3");
    shot.click("play/next");
    assert_eq!(shot.label("play/place"), "2 of 3");
    shot.click("play/before");
    assert_eq!(now(&mut shot).as_deref(), Some("slide001"));
    shot.click("play/fill");
    assert!(is_large(&mut shot));
    shot.click("play/stop");
    assert_eq!(now(&mut shot), None);
    assert!(!is_large(&mut shot), "the window is as it was");
}

/// Where the canvas is in the window: its left, top, right and bottom, and
/// how big the window is.
fn room(shot: &mut Shot) -> ([f32; 4], (f32, f32)) {
    let own = shot.canvas();
    let size = shot.with(|_, window, _| window.viewport_size());
    let (right, bottom) = (
        own.origin.x + own.size.width,
        own.origin.y + own.size.height,
    );
    let all = [own.origin.x, own.origin.y, right, bottom].map(f32::from);
    (all, (size.width.into(), size.height.into()))
}

#[test]
fn nothing_lies_over_a_screen_in_a_window() {
    let mut shot = deck();
    shot.press("cmd-alt-enter");
    assert_eq!(shot.label("play/title"), "home.zob");
    let ([left, top, right, bottom], (w, h)) = room(&mut shot);
    let near = |one: f32, other: f32| (one - other).abs() < 0.5;
    assert!(near(left, EDGE) && near(right, w - EDGE), "{left} {right}");
    assert!(near(top, super::super::tabs::TALL + EDGE), "{top}");
    assert!(near(bottom, h - BELOW), "{bottom}");
    // The bar has room of its own, so it can stay.
    for _ in 0..6 {
        shot.settle();
    }
    assert!(shot.has("play"));
    // A screen has the whole display, when it is to fill that.
    shot.press("f");
    assert!(!shot.has("play/title"));
    let (all, (w, h)) = room(&mut shot);
    assert_eq!(all, [0.0, 0.0, w, h]);
    shot.press("f");
    assert!(shot.has("play/title"));
}

#[test]
fn a_window_that_was_large_stays_so() {
    let mut shot = deck();
    shot.with(|_, window, _| window.toggle_fullscreen());
    shot.press("cmd-alt-enter escape");
    assert!(is_large(&mut shot));
    shot.press("cmd-alt-enter f escape");
    assert!(!is_large(&mut shot));
}

#[test]
fn closing_ends_it_and_keeps_the_design() {
    let mut shot = deck();
    shot.press("cmd-alt-enter cmd-w");
    assert_eq!(now(&mut shot), None);
    assert!(shot.has("tab/0"));
    // Another design comes to the front, such as one opened from a folder.
    shot.press("cmd-alt-enter f");
    let first = shot.board();
    shot.open("other.zob", &[rect("one00000", 0.0, 0.0, 50.0, 50.0)]);
    assert!(shot.with(|_, _, cx| first.read(cx).playing().is_none()));
    assert!(!is_large(&mut shot) && shot.has("tab/1"));
}

#[test]
fn a_page_without_screens_is_not_played() {
    let mut shot = Shot::with_design(&[rect("one00000", 0.0, 0.0, 50.0, 50.0)]);
    shot.press("cmd-alt-enter");
    assert_eq!(now(&mut shot), None);
    let said = shot.message().unwrap();
    assert_eq!(said, "There is no screen to play on this page.");
    // Nor is the start screen.
    let mut home = Shot::blind();
    home.press("cmd-alt-enter");
    assert!(home.message().is_none());
}

#[test]
fn agents_go_on_while_a_page_is_played() {
    let mut shot = deck();
    let board = shot.board();
    let design = shot.with(|_, _, cx| board.read(cx).design().clone());
    shot.press("cmd-alt-enter end f");
    let remove = |shot: &mut Shot, layer: &str| {
        edit(&design, &claude(), |draft| {
            draft.remove(&zoba_doc::testing::path(layer), zoba_doc::Users::Refuse)
        });
        shot.with(|_, _, cx| board.update(cx, crate::board::Board::catch_up));
    };
    remove(&mut shot, "slide003");
    assert_eq!(now(&mut shot).as_deref(), Some("slide001"));
    remove(&mut shot, "slide001");
    assert_eq!(now(&mut shot).as_deref(), Some("slide002"));
    // With the last one it is over, and the window is as it was.
    remove(&mut shot, "slide002");
    assert_eq!(now(&mut shot), None);
    assert!(!is_large(&mut shot) && shot.has("export"));
}
