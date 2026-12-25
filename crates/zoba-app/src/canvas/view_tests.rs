//
//  Zoba
//  view_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use std::{cell::RefCell, rc::Rc};

use gpui_kit::{
    AppContext as _, ClipboardItem, EntityInputHandler as _, MouseButton, PinchEvent, ScrollDelta,
    ScrollEvent, TestAppContext, TouchPhase, VisualTestContext, point, px,
};
use serde_json::Value as Json;
use zoba_doc::testing::path;
use zoba_file::Path;
use zoba_hand::Tool;

use super::*;
use crate::{
    keys,
    testing::{Mouse as _, Room, keys as keys_of, rect, spot},
};

/// Two cards and a text, seen as they are.
fn cards() -> Vec<Json> {
    vec![
        rect("card0001", 100.0, 100.0, 200.0, 100.0),
        rect("card0002", 400.0, 100.0, 200.0, 100.0),
        json!({"id": "title001", "type": "text", "text": "Rent", "x": 100, "y": 300, "size": 40}),
    ]
}

/// The window of these tests: a canvas that fills it. It does what the real
/// one does with the shortcuts.
struct Pane(Entity<CanvasView>);

impl Render for Pane {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let canvas = self.0.clone();
        let board = self.0.clone();
        div()
            .size_full()
            .key_context("Zoba")
            .on_action(move |keys::Do(act), _, cx| canvas.update(cx, |own, cx| own.act(*act, cx)))
            .on_action(move |keys::Take(kind), _, cx| {
                board.update(cx, |own, cx| {
                    own.work(cx, |hand| hand.take(kind.tool()));
                });
            })
            .child(self.0.clone())
    }
}

struct Table<'a> {
    _room: Room,
    board: Entity<Board>,
    canvas: Entity<CanvasView>,
    cx: &'a mut VisualTestContext,
}

fn table(cx: &mut TestAppContext) -> Table<'_> {
    let room = Room::new();
    let board = room.board(&cards(), cx);
    cx.update(keys::init);
    let mut canvas = None;
    let (_, cx) = cx.add_window_view(|window, cx| {
        let own = cx.new(|cx| CanvasView::on(Easel::Blind, Sheet::default(), window, cx));
        canvas = Some(own.clone());
        Pane(own)
    });
    let canvas = canvas.unwrap();
    canvas.update_in(cx, |canvas, window, cx| {
        canvas.show(Some(board.clone()), cx);
        window.focus(&canvas.focus, cx);
    });
    cx.run_until_parked();
    board.update(cx, |board, cx| {
        board.with(cx, |hand| hand.look_from(zoba_view::Camera::default()));
    });
    cx.run_until_parked();
    Table {
        _room: room,
        board,
        canvas,
        cx,
    }
}

impl Table<'_> {
    fn hand<R>(&mut self, look: impl FnOnce(&Hand) -> R) -> R {
        self.board.read_with(self.cx, |board, _| look(board.hand()))
    }

    fn picked(&mut self) -> Vec<Path> {
        self.hand(|hand| hand.picked().to_vec())
    }

    fn click(&mut self, x: f32, y: f32) {
        self.cx.simulate_click(spot(x, y), Modifiers::default());
    }

    fn double_click(&mut self, x: f32, y: f32) {
        for count in [1, 2] {
            self.cx.simulate_event(gpui_kit::MouseDownEvent {
                button: MouseButton::Left,
                position: spot(x, y),
                modifiers: Modifiers::default(),
                click_count: count,
                first_mouse: false,
            });
            self.cx.simulate_event(gpui_kit::MouseUpEvent {
                button: MouseButton::Left,
                position: spot(x, y),
                modifiers: Modifiers::default(),
                click_count: count,
            });
        }
    }

    fn keys(&mut self, layer: &str) -> Json {
        let design = self
            .board
            .read_with(self.cx, |board, _| board.design().clone());
        keys_of(&design, layer)
    }
}

#[gpui_kit::test]
fn a_click_selects_and_a_drag_moves(cx: &mut TestAppContext) {
    let mut table = table(cx);
    table.click(150.0, 150.0);
    assert_eq!(table.picked(), [path("card0001")]);
    table
        .cx
        .drag((150.0, 150.0), (150.0, 190.0), Modifiers::default());
    assert_eq!(table.keys("card0001")["y"], json!(140));
    // With ⌥ a copy goes instead.
    let before = table.hand(|hand| hand.view().doc().layer_count());
    let alt = Modifiers::alt();
    table.cx.drag((150.0, 190.0), (150.0, 300.0), alt);
    assert_eq!(table.keys("card0001")["y"], json!(140));
    assert_eq!(
        table.hand(|hand| hand.view().doc().layer_count()),
        before + 1
    );
}

#[gpui_kit::test]
fn a_drag_goes_on_beyond_the_canvas(cx: &mut TestAppContext) {
    let mut table = table(cx);
    let none = Modifiers::default();
    table.cx.drag((150.0, 150.0), (-300.0, 150.0), none);
    assert_eq!(table.keys("card0001")["x"], json!(-350));
    assert!(!table.hand(Hand::is_busy));
}

#[gpui_kit::test]
fn a_button_that_came_up_elsewhere_ends_the_drag(cx: &mut TestAppContext) {
    let mut table = table(cx);
    let none = Modifiers::default();
    let start = spot(150.0, 150.0);
    table.cx.simulate_mouse_down(start, MouseButton::Left, none);
    table
        .cx
        .simulate_mouse_move(spot(180.0, 150.0), MouseButton::Left, none);
    assert!(table.hand(Hand::is_busy));
    table.cx.simulate_mouse_move(spot(190.0, 150.0), None, none);
    assert!(!table.hand(Hand::is_busy));
}

#[gpui_kit::test]
fn the_wheel_moves_the_page_and_goes_closer_with_command(cx: &mut TestAppContext) {
    let mut table = table(cx);
    let scroll = |table: &mut Table, y: f32, modifiers| {
        table.cx.simulate_event(ScrollEvent {
            position: spot(200.0, 150.0),
            delta: ScrollDelta::Pixels(point(px(0.0), px(y))),
            modifiers,
            touch_phase: TouchPhase::Moved,
            ..ScrollEvent::default()
        });
        table.hand(Hand::camera)
    };
    let before = table.hand(Hand::camera);
    let after = scroll(&mut table, -30.0, Modifiers::default());
    assert!(
        (after.y - before.y - 30.0).abs() < 1e-6,
        "{before:?} {after:?}"
    );
    let closer = scroll(&mut table, 40.0, crate::testing::COMMAND);
    assert!(closer.zoom > after.zoom);
    // What is under the pointer stays there.
    let under = |camera: zoba_view::Camera| camera.page((200.0, 150.0));
    let (one, two) = (under(after), under(closer));
    assert!((one.0 - two.0).abs() < 1e-6 && (one.1 - two.1).abs() < 1e-6);
    table.cx.simulate_event(PinchEvent {
        position: spot(200.0, 150.0),
        delta: -0.5,
        modifiers: Modifiers::default(),
        phase: TouchPhase::Moved,
    });
    let farther = table.hand(Hand::camera).zoom;
    assert!((farther - closer.zoom / 2.0).abs() < 1e-6);
}

#[gpui_kit::test]
fn space_moves_the_page_with_the_mouse(cx: &mut TestAppContext) {
    let mut table = table(cx);
    table
        .cx
        .simulate_mouse_move(spot(500.0, 400.0), None, Modifiers::default());
    table.cx.simulate_event(KeyDownEvent {
        keystroke: gpui_kit::Keystroke::parse("space").unwrap(),
        is_held: false,
        prefer_character_input: false,
    });
    assert_eq!(table.hand(Hand::cursor), Cursor::Open);
    let none = Modifiers::default();
    table.cx.drag((500.0, 400.0), (520.0, 390.0), none);
    let camera = table.hand(Hand::camera);
    assert!((camera.x + 20.0).abs() < 1e-6 && (camera.y - 10.0).abs() < 1e-6);
    table.cx.simulate_event(KeyUpEvent {
        keystroke: gpui_kit::Keystroke::parse("space").unwrap(),
    });
    assert_eq!(table.hand(Hand::cursor), Cursor::Arrow);
    assert!(table.picked().is_empty());
}

#[gpui_kit::test]
fn arrows_move_what_is_selected_and_grow_it_with_command(cx: &mut TestAppContext) {
    let mut table = table(cx);
    table.click(150.0, 150.0);
    table
        .cx
        .simulate_keystrokes(&crate::testing::here("right shift-down cmd-right"));
    let card = table.keys("card0001");
    assert_eq!(
        (&card["x"], &card["y"], &card["w"]),
        (&json!(101), &json!(110), &json!(201))
    );
}

#[gpui_kit::test]
fn digits_say_how_solid_it_is(cx: &mut TestAppContext) {
    let mut table = table(cx);
    // Nothing is selected, so there is nothing to change.
    table.cx.simulate_keystrokes("5");
    assert_eq!(table.keys("card0001").get("opacity"), None);
    table.click(150.0, 150.0);
    table.cx.simulate_keystrokes("5");
    assert_eq!(table.keys("card0001")["opacity"], json!(0.5));
    table.cx.simulate_keystrokes("4");
    assert_eq!(table.keys("card0001")["opacity"], json!(0.54));
    table.cx.simulate_keystrokes("0");
    assert_eq!(table.keys("card0001").get("opacity"), None, "all of it");
}

#[gpui_kit::test]
fn tools_are_taken_with_their_keys_and_escape_puts_them_back(cx: &mut TestAppContext) {
    let mut table = table(cx);
    table.cx.simulate_keystrokes("r");
    let tool = table.hand(|hand| hand.tool().clone());
    assert_eq!(tool, Tool::Draw(zoba_hand::Shape::Rect));
    table.cx.simulate_keystrokes("escape");
    assert_eq!(table.hand(|hand| hand.tool().clone()), Tool::Move);
    table.click(150.0, 150.0);
    table.cx.simulate_keystrokes("escape");
    assert!(table.picked().is_empty());
}

#[gpui_kit::test]
fn a_double_click_on_a_text_lets_one_write_in_it(cx: &mut TestAppContext) {
    let mut table = table(cx);
    table.double_click(120.0, 325.0);
    assert!(table.hand(Hand::is_typing));
    assert!(table.canvas.read_with(table.cx, |own, _| own.is_typing()));
    // Letters are letters now, also those that take a tool.
    table.cx.simulate_keystrokes(&crate::testing::here("cmd-a"));
    table.cx.simulate_input("river");
    table.cx.simulate_keystrokes("left backspace enter");
    assert_eq!(table.hand(|hand| hand.tool().clone()), Tool::Move);
    table.cx.simulate_keystrokes("escape");
    assert!(!table.hand(Hand::is_typing));
    assert_eq!(table.keys("title001")["text"], json!("riv\nr"));
}

#[gpui_kit::test]
fn input_methods_can_write_too(cx: &mut TestAppContext) {
    let mut table = table(cx);
    table.double_click(120.0, 325.0);
    table.cx.simulate_keystrokes(&crate::testing::here("cmd-a"));
    let canvas = table.canvas.clone();
    canvas.update_in(table.cx, |canvas, window, cx| {
        canvas.replace_and_mark_text_in_range(None, "né", Some(2..2), window, cx);
        assert_eq!(canvas.marked_text_range(window, cx), Some(0..2));
        canvas.replace_and_mark_text_in_range(None, "né😀", Some(4..4), window, cx);
        canvas.unmark_text(window, cx);
        assert_eq!(canvas.marked_text_range(window, cx), None);
        let selected = canvas.selected_text_range(false, window, cx).unwrap();
        assert_eq!(selected.range, 4..4);
        let mut adjusted = None;
        // The middle of a letter isn't a place to cut, so all of it comes.
        let text = canvas.text_for_range(0..3, &mut adjusted, window, cx);
        assert_eq!((text.as_deref(), adjusted), (Some("né😀"), Some(0..4)));
        let all = canvas.bounds();
        let first = canvas.bounds_for_range(0..1, all, window, cx).unwrap();
        assert!(first.origin.x >= px(99.0) && first.size.height > px(30.0));
        let at =
            canvas.character_index_for_point(first.origin + point(px(1.0), px(9.0)), window, cx);
        assert_eq!(at, Some(0));
        canvas.paste(ClipboardItem::new_string("!".into()), window, cx);
        canvas.replace_text_in_range(None, "?", window, cx);
    });
    table.cx.simulate_keystrokes("escape");
    assert_eq!(table.keys("title001")["text"], json!("né😀!?"));
}

#[gpui_kit::test]
fn the_caret_blinks_until_something_is_typed(cx: &mut TestAppContext) {
    let mut table = table(cx);
    table.double_click(120.0, 325.0);
    let is_seen = |table: &mut Table| table.canvas.read_with(table.cx, |own, _| own.caret.0);
    assert!(is_seen(&mut table));
    table.cx.executor().advance_clock(BLINK * 11 / 10);
    table.cx.run_until_parked();
    assert!(!is_seen(&mut table));
    table.cx.simulate_input("a");
    assert!(is_seen(&mut table));
}

#[gpui_kit::test]
fn the_right_button_selects_and_asks_for_a_menu(cx: &mut TestAppContext) {
    let mut table = table(cx);
    let wishes = Rc::new(RefCell::new(Vec::new()));
    let own = Rc::clone(&wishes);
    table.cx.update(|_, cx| {
        cx.subscribe(&table.canvas, move |_, wish: &Wish, _| {
            own.borrow_mut().push(wish.clone());
        })
        .detach();
    });
    let (at, none) = (spot(450.0, 150.0), Modifiers::default());
    table.cx.simulate_mouse_down(at, MouseButton::Right, none);
    table.cx.simulate_mouse_up(at, MouseButton::Right, none);
    assert_eq!(table.picked(), [path("card0002")]);
    assert_eq!(*wishes.borrow(), [Wish::Pressed, Wish::Menu(at)]);
}

#[gpui_kit::test]
fn the_pointer_that_left_points_at_nothing(cx: &mut TestAppContext) {
    let mut table = table(cx);
    let none = Modifiers::default();
    table.cx.simulate_mouse_move(spot(150.0, 150.0), None, none);
    assert_eq!(
        table.hand(|hand| hand.hovered().cloned()),
        Some(path("card0001"))
    );
    table.cx.simulate_event(gpui_kit::MouseExitEvent {
        position: spot(-5.0, 150.0),
        pressed_button: None,
        modifiers: none,
    });
    assert_eq!(table.hand(|hand| hand.hovered().cloned()), None);
}

#[gpui_kit::test]
fn a_hint_says_how_to_stop_changing_points(cx: &mut TestAppContext) {
    let mut table = table(cx);
    let hint = |table: &mut Table| table.canvas.read_with(table.cx, |own, _| own.worn.hint);
    assert_eq!(hint(&mut table), None);
    table.cx.simulate_keystrokes("p");
    table.click(300.0, 400.0);
    table.click(360.0, 420.0);
    assert!(hint(&mut table).unwrap().contains("points"));
    table.cx.simulate_keystrokes("enter");
    assert_eq!(hint(&mut table), None);
}

#[gpui_kit::test]
fn a_canvas_without_a_design_hears_nothing(cx: &mut TestAppContext) {
    let mut table = table(cx);
    let canvas = table.canvas.clone();
    canvas.update(table.cx, |canvas, cx| canvas.show(None, cx));
    table.click(150.0, 150.0);
    table.cx.simulate_keystrokes("right 5 space escape");
    canvas.read_with(table.cx, |canvas, _| {
        assert!(canvas.board().is_none() && canvas.sheet.lock().scene.is_none());
    });
}
