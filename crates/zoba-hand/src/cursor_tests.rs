//
//  Zoba
//  cursor_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for what the pointer looks like.

use serde_json::{Value as Json, json};
use zoba_doc::testing::path;

use super::*;
use crate::{
    Coat, Extras, Keys, Press, Shape,
    testing::{Table, page},
};

const NONE: Keys = Keys {
    shift: false,
    alt: false,
    command: false,
    control: false,
    space: false,
};
const ALT: Keys = Keys { alt: true, ..NONE };
const SPACE: Keys = Keys {
    space: true,
    ..NONE
};

fn at(table: &mut Table, x: f64, y: f64) -> Cursor {
    table.hand.point((x, y), NONE);
    table.hand.cursor()
}

/// A card from 100, 100 to 300, 200.
fn card(more: &Json) -> Table {
    let mut own = json!({"id": "card0000", "type": "frame", "x": 100, "y": 100, "w": 200, "h": 100,
        "fill": "#FFFFFF"});
    let map = own.as_object_mut().unwrap();
    map.extend(more.as_object().unwrap().clone());
    let mut table = Table::new(&[own]);
    table.pick(&["card0000"]);
    table
}

#[test]
fn it_says_what_a_handle_does() {
    let mut table = card(&json!({}));
    assert_eq!(table.hand.cursor(), Cursor::Arrow, "the pointer is nowhere");
    assert_eq!(at(&mut table, 200.0, 160.0), Cursor::Arrow);
    assert_eq!(at(&mut table, 300.0, 150.0), Cursor::Size(0.0));
    assert_eq!(at(&mut table, 200.0, 100.0), Cursor::Size(90.0));
    assert_eq!(at(&mut table, 100.0, 100.0), Cursor::Size(45.0));
    assert_eq!(at(&mut table, 300.0, 100.0), Cursor::Size(135.0));
    assert_eq!(at(&mut table, 312.0, 212.0), Cursor::Turn(45.0));
    assert_eq!(at(&mut table, 88.0, 88.0), Cursor::Turn(225.0));
    assert_eq!(
        at(&mut table, 114.0, 114.0),
        Cursor::Arrow,
        "rounding a corner"
    );
    table.hand.leave();
    assert_eq!(table.hand.cursor(), Cursor::Arrow);
}

#[test]
fn it_turns_with_what_it_is_on() {
    let mut table = card(&json!({"rotate": 90}));
    // Turned, its left side is on top.
    assert_eq!(at(&mut table, 200.0, 50.0), Cursor::Size(90.0));
    let mut table = card(&json!({"rotate": 30}));
    let (x, y) = table.hand.frame().unwrap().at(Grip::new(1, 0));
    assert_eq!(at(&mut table, x, y), Cursor::Size(30.0));
    let mut table = card(&json!({"flip": "x"}));
    assert_eq!(at(&mut table, 100.0, 100.0), Cursor::Size(45.0));
}

#[test]
fn it_shows_what_goes_on() {
    let mut table = card(&json!({}));
    let mut drag = |from, to, keys| {
        table.start(from, to, keys);
        let cursor = table.hand.cursor();
        table.hand.cancel();
        cursor
    };
    assert_eq!(drag((200.0, 150.0), (240.0, 150.0), NONE), Cursor::Arrow);
    assert_eq!(drag((200.0, 150.0), (240.0, 150.0), ALT), Cursor::Copy);
    assert_eq!(
        drag((300.0, 150.0), (340.0, 180.0), NONE),
        Cursor::Size(0.0)
    );
    let Cursor::Turn(angle) = drag((312.0, 212.0), (200.0, 300.0), NONE) else {
        panic!("it turns");
    };
    assert!((angle - 45.0 - 61.0).abs() < 1.5, "{angle}");
    assert_eq!(drag((500.0, 500.0), (600.0, 600.0), NONE), Cursor::Arrow);

    assert_eq!(drag((200.0, 150.0), (240.0, 150.0), SPACE), Cursor::Closed);
    table.hand.point((500.0, 500.0), SPACE);
    assert_eq!(table.hand.cursor(), Cursor::Open);
}

#[test]
fn each_tool_has_its_own() {
    let mut table = card(&json!({}));
    let mut with = |tool: Tool| {
        table.hand.take(tool);
        let still = at(&mut table, 500.0, 500.0);
        table.start((500.0, 500.0), (600.0, 600.0), NONE);
        let moving = table.hand.cursor();
        table.hand.cancel();
        (still, moving)
    };
    assert_eq!(with(Tool::Hand), (Cursor::Open, Cursor::Closed));
    assert_eq!(
        with(Tool::Draw(Shape::Rect)),
        (Cursor::Cross, Cursor::Cross)
    );
    assert_eq!(with(Tool::Pencil), (Cursor::Cross, Cursor::Cross));
    assert_eq!(with(Tool::Pen).0, Cursor::Cross);
    assert_eq!(with(Tool::Comment).0, Cursor::Cross);
}

#[test]
fn words_have_a_bar() {
    let mut table = Table::new(
        &[json!({"id": "words000", "type": "text", "x": 100, "y": 100,
        "text": "Rent is due", "size": 40})],
    );
    table.hand.write_in(&path("words000"));
    assert_eq!(at(&mut table, 140.0, 120.0), Cursor::Words);
    assert_eq!(at(&mut table, 140.0, 400.0), Cursor::Arrow);
    table.start((110.0, 120.0), (200.0, 120.0), NONE);
    assert_eq!(table.hand.cursor(), Cursor::Words);
}

#[test]
fn it_shows_what_a_layout_a_guide_and_a_ruler_do() {
    let children = json!([{"id": "one00000", "type": "rect", "w": 60, "h": 60},
        {"id": "two00000", "type": "rect", "w": 60, "h": 60}]);
    let mut table = card(&json!({"layout": "row", "gap": 40, "padding": 20, "children": children}));
    assert_eq!(at(&mut table, 200.0, 150.0), Cursor::Size(0.0), "the gap");
    assert_eq!(
        at(&mut table, 200.0, 111.0),
        Cursor::Size(90.0),
        "the padding"
    );
    table.start((200.0, 150.0), (210.0, 150.0), NONE);
    assert_eq!(table.hand.cursor(), Cursor::Size(0.0));
    table.hand.cancel();

    table.edit(|draft| {
        let guides = json!({"guides": {"x": [500], "y": [600]}});
        draft.update_page(page(), guides.as_object().unwrap())
    });
    table.hand.show_extras(Extras {
        rulers: true,
        ..Extras::default()
    });
    assert_eq!(at(&mut table, 500.0, 400.0), Cursor::Size(0.0));
    assert_eq!(at(&mut table, 400.0, 600.0), Cursor::Size(90.0));
    assert_eq!(at(&mut table, 10.0, 400.0), Cursor::Size(0.0));
    assert_eq!(at(&mut table, 400.0, 10.0), Cursor::Size(90.0));
    assert_eq!(at(&mut table, 10.0, 10.0), Cursor::Arrow);
    table.start((400.0, 10.0), (400.0, 300.0), NONE);
    assert_eq!(table.hand.cursor(), Cursor::Size(90.0));
}

#[test]
fn a_comment_has_a_finger() {
    let mut table = card(&json!({}));
    table.edit(|draft| {
        draft
            .add_comment(zoba_doc::NewComment {
                on: page(),
                x: 500.0,
                y: 500.0,
                first: zoba_file::Reply {
                    by: "Rudo".into(),
                    agent: false,
                    at: "2026-12-24T03:00:00Z".into(),
                    text: "Larger?".into(),
                },
            })
            .map(|_| ())
    });
    assert_eq!(at(&mut table, 510.0, 490.0), Cursor::Finger);
}

#[test]
fn paint_and_points_have_theirs() {
    let stops = json!([["#FF0000", 0], ["#0000FF", 1]]);
    let mut table = card(
        &json!({"type": "rect", "fill": {"paint": "linear", "from": [0, 0.5],
        "to": [1, 0.5], "stops": stops}}),
    );
    assert!(table.hand.edit_coat(Coat::of_fill(path("card0000"), 0)));
    assert_eq!(
        at(&mut table, 300.0, 150.0),
        Cursor::Arrow,
        "not the side of the card"
    );
    table.hand.stop_coat();
    assert!(table.hand.edit_points(&path("card0000")));
    assert_eq!(at(&mut table, 300.0, 150.0), Cursor::Arrow);

    let mut table = Table::new(&[]);
    let drawing = b"<svg viewBox=\"0 0 400 100\"/>".to_vec();
    let ready = crate::Ready::picture("Logo", drawing, 2000.0).unwrap();
    table.hand.put(&ready, crate::Spot::At(500.0, 400.0));
    table.take_in();
    let own = table.hand.picked()[0].clone();
    assert!(table.hand.crop(&own));
    assert_eq!(at(&mut table, 500.0, 400.0), Cursor::Open);
    assert_eq!(at(&mut table, 700.0, 400.0), Cursor::Size(0.0));
    assert_eq!(at(&mut table, 700.0, 350.0), Cursor::Size(135.0));
    table.hand.press(Press {
        at: (500.0, 400.0),
        clicks: 1,
        ..Press::default()
    });
    assert_eq!(table.hand.cursor(), Cursor::Closed);
}
