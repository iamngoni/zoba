//
//  Zoba
//  player_tests.rs
//
//  Created by Ngonidzashe Mangudya on 31/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for the canvas while a page is played.

use gpui_kit::{Modifiers, point, px};
use serde_json::json;

use crate::{look::Wanted, shots::Shot, testing::rect};

/// Two slides, the first red and the second blue, and what sticks out of
/// the first.
fn slides() -> Vec<serde_json::Value> {
    let slide = |id: &str, x: i32, fill: &str| {
        json!({"id": id, "type": "frame", "x": x, "w": 1600, "h": 900, "fill": fill, "children": [
            {"type": "rect", "x": -200, "y": 0, "w": 300, "h": 100, "fill": "#00FF00"},
        ]})
    };
    vec![
        slide("slide001", 0, "#FF0000"),
        slide("slide002", 2000, "#0000FF"),
    ]
}

#[test]
fn a_slide_is_all_there_is_in_the_window() {
    let mut shot = Shot::new(Wanted::Light, (800.0, 600.0));
    shot.open("deck.zob", &slides());
    shot.press("cmd-alt-enter");
    // The bar goes when nothing has moved for a while.
    for _ in 0..6 {
        shot.settle();
    }
    assert!(!shot.has("play"));
    let first = shot.take("play-first");
    let at = |image: &image::RgbaImage, x: u32, y: u32| {
        let own = image.get_pixel(x, y).0;
        [own[0], own[1], own[2]]
    };
    // 800 wide is half of it, so there are 75 points above and below, and
    // two pixels in each.
    assert_eq!(at(&first, 800, 600), [255, 0, 0]);
    assert_eq!(at(&first, 20, 170), [0, 255, 0]);
    assert_eq!(at(&first, 800, 100), [0, 0, 0]);
    assert_eq!(at(&first, 800, 1100), [0, 0, 0]);
    shot.press("right");
    let second = shot.take("play-second");
    assert_eq!(at(&second, 800, 600), [0, 0, 255]);
    // The pointer brings the bar back.
    shot.window(|window, cx| {
        let moved = gpui_kit::MouseMoveEvent {
            position: point(px(300.0), px(200.0)),
            pressed_button: None,
            modifiers: Modifiers::default(),
        };
        window.dispatch_event(gpui_kit::InputEvent::to_platform_input(moved), cx);
    });
    assert!(shot.has("play"));
    assert_eq!(shot.label("play/place"), "2 of 2");
    shot.take("play-bar");
}

#[test]
fn the_mouse_changes_nothing_while_a_page_is_played() {
    let mut shot = Shot::with_design(&[
        json!({"id": "phone001", "type": "frame", "w": 400, "h": 3000, "children": [
            rect("one00000", 0.0, 0.0, 400.0, 3000.0),
        ]}),
        json!({"id": "phone002", "type": "frame", "x": 600, "w": 400, "h": 800, "children": [
            rect("two00000", 0.0, 0.0, 400.0, 800.0),
        ]}),
    ]);
    let doc = shot.doc();
    let was = shot.hand(|hand| hand.camera());
    shot.press("cmd-alt-enter");
    let top = |shot: &mut Shot| {
        let board = shot.board();
        shot.with(|_, _, cx| board.read(cx).playing().unwrap().camera().y)
    };
    let scroll = |shot: &mut Shot, by: f32| {
        let at = shot.canvas().center();
        shot.window(|window, cx| {
            let event = gpui_kit::ScrollEvent {
                position: at,
                delta: gpui_kit::ScrollDelta::Pixels(point(px(0.0), px(by))),
                ..gpui_kit::ScrollEvent::default()
            };
            window.dispatch_event(gpui_kit::InputEvent::to_platform_input(event), cx);
        });
    };
    let start = top(&mut shot);
    scroll(&mut shot, -90.0);
    assert!(top(&mut shot) > start + 50.0);
    // Dragging isn't moving, but its click leads on, and to nowhere after the
    // last screen.
    let middle = shot.canvas().center();
    let away = middle + point(px(80.0), px(60.0));
    for _ in 0..3 {
        shot.drag(middle, away, Modifiers::default());
    }
    assert_eq!(shot.label("play/place"), "2 of 2");
    // Letters, digits and what deletes layers do nothing either.
    shot.press("5 delete v cmd-d cmd-z");
    shot.press("escape");
    assert_eq!(shot.doc(), doc);
    assert_eq!(shot.hand(|hand| hand.camera()), was, "it is as it was");
    assert!(shot.picked().is_empty());
}
