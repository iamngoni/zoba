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
fn a_slide_is_all_there_is_on_the_display() {
    let mut shot = Shot::new(Wanted::Light, (800.0, 600.0));
    shot.open("deck.zob", &slides());
    shot.press("cmd-alt-enter");
    shot.take("play-window");
    shot.press("f");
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

/// Moves the pointer there without pressing anything.
fn point_at(shot: &mut Shot, (x, y): (f64, f64)) {
    let at = on_screen(shot, (x, y));
    shot.window(|window, cx| {
        let moved = gpui_kit::MouseMoveEvent {
            position: at,
            pressed_button: None,
            modifiers: Modifiers::default(),
        };
        window.dispatch_event(gpui_kit::InputEvent::to_platform_input(moved), cx);
    });
}

/// Where a point of the page is in the window, while that page is played.
fn on_screen(shot: &mut Shot, (x, y): (f64, f64)) -> gpui_kit::Point<gpui_kit::Pixels> {
    let (board, origin) = (shot.board(), shot.canvas().origin);
    let own = zoba_doc::Rect {
        x,
        y,
        w: 0.0,
        h: 0.0,
    };
    let own = shot.with(|_, _, cx| {
        let camera = board.read(cx).playing().unwrap().camera();
        camera.on_canvas(&own)
    });
    #[expect(clippy::cast_possible_truncation, reason = "it is in a small window")]
    let (x, y) = (own.x as f32, own.y as f32);
    origin + point(px(x), px(y))
}

/// A list, a page that a click on its row leads to, and a sheet over that.
fn app() -> Vec<serde_json::Value> {
    let screen = |id: &str, x: i32, fill: &str, children: serde_json::Value| json!({"id": id, "type": "frame", "x": x, "w": 400, "h": 800, "fill": fill, "children": children});
    let button = |id: &str, go: serde_json::Value| json!({"id": id, "type": "rect", "x": 50, "y": 50, "w": 300, "h": 100, "fill": "#FFFFFF", "go": go});
    vec![
        screen(
            "list0001",
            0,
            "#FF0000",
            json!([button(
                "row00001",
                json!({"to": "bill0001", "move": "push"})
            ),]),
        ),
        screen(
            "bill0001",
            1000,
            "#0000FF",
            json!([
                button("more0001", json!({"to": "sheet001", "as": "over", "move": "up"})),
                {"id": "away0001", "type": "rect", "x": 50, "y": 200, "w": 300, "h": 100,
                 "fill": "#FFFF00", "go": "back"},
            ]),
        ),
        json!({"id": "sheet001", "type": "frame", "x": 2000, "w": 400, "h": 300, "fill": "#00FF00"}),
    ]
}

fn showing(shot: &mut Shot) -> String {
    let board = shot.board();
    shot.with(|_, _, cx| board.read(cx).playing().unwrap().now().to_string())
}

fn is_moving(shot: &mut Shot) -> bool {
    let board = shot.board();
    shot.with(|_, _, cx| board.read(cx).playing().unwrap().is_moving())
}

#[test]
fn a_click_leads_where_the_layer_says() {
    let mut shot = Shot::new(Wanted::Light, (1000.0, 800.0));
    shot.open("app.zob", &app());
    shot.press("cmd-alt-enter");
    point_at(&mut shot, (200.0, 100.0));
    let cursor = |shot: &mut Shot| {
        let view = shot.with(|shell, _, cx| shell.read(cx).canvas().clone());
        shot.with(|_, _, cx| view.read(cx).cursor())
    };
    assert_eq!(cursor(&mut shot), zoba_hand::Cursor::Finger);
    point_at(&mut shot, (200.0, 500.0));
    assert_eq!(cursor(&mut shot), zoba_hand::Cursor::Arrow);
    // Beside it there is nothing, and what there is shines for a moment.
    let beside = on_screen(&mut shot, (200.0, 500.0));
    shot.click_at(beside);
    assert_eq!(showing(&mut shot), "list0001");
    for _ in 0..3 {
        shot.settle();
    }
    assert!(!is_moving(&mut shot), "nothing goes on for ever");

    let row = on_screen(&mut shot, (200.0, 100.0));
    shot.click_at(row);
    shot.settle();
    shot.settle();
    assert_eq!(showing(&mut shot), "bill0001");
    assert!(!is_moving(&mut shot));
    let more = on_screen(&mut shot, (1200.0, 100.0));
    shot.click_at(more);
    shot.settle();
    let over = shot.take("play-over");
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "it is in a small window"
    )]
    let at = |image: &image::RgbaImage, at: gpui_kit::Point<gpui_kit::Pixels>| {
        let (x, y) = (f32::from(at.x) as u32, f32::from(at.y) as u32);
        let own = image.get_pixel(x * 2, y * 2).0;
        [own[0], own[1], own[2]]
    };
    let low = on_screen(&mut shot, (1200.0, 700.0));
    assert_eq!(at(&over, low), [0, 255, 0]);
    let high = on_screen(&mut shot, (1200.0, 400.0));
    let dark = at(&over, high);
    assert!(dark[0] == 0 && (100..200).contains(&dark[2]), "{dark:?}");
    // A click beside it takes it away, and the button leads back.
    shot.click_at(high);
    shot.settle();
    let away = on_screen(&mut shot, (1200.0, 250.0));
    shot.click_at(away);
    shot.settle();
    assert_eq!(showing(&mut shot), "list0001");
}

#[test]
fn nothing_moves_for_those_who_want_it_calm() {
    let mut shot = Shot::with_design(&app());
    shot.with(|_, _, cx| cx.set_reduce_motion(true));
    shot.press("cmd-alt-enter");
    let row = on_screen(&mut shot, (200.0, 100.0));
    shot.click_at(row);
    assert_eq!(showing(&mut shot), "bill0001");
    assert!(!is_moving(&mut shot));
}

#[test]
fn what_is_no_screen_of_the_page_is_called_by_its_name() {
    let mut layers = app();
    layers[0]["children"][0]["go"] = json!("badge001");
    layers.push(json!({"id": "badge001", "type": "component", "name": "Badge", "x": 3000, "w": 300, "h": 300}));
    let mut shot = Shot::with_design(&layers);
    shot.press("cmd-alt-enter");
    let row = on_screen(&mut shot, (200.0, 100.0));
    shot.click_at(row);
    point_at(&mut shot, (3100.0, 100.0));
    assert_eq!(shot.label("play/place"), "Badge");
}
