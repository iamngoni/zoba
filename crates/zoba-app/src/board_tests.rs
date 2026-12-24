//
//  Zoba
//  board_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use std::{cell::RefCell, rc::Rc};

use gpui_kit::{Entity, TestAppContext};
use serde_json::{Value as Json, json};
use zoba_doc::testing::{map, path};
use zoba_hand::{Keys, Spot};

use super::*;
use crate::testing::{Room, change, claude, keys, rect};

const SIZE: (f64, f64) = (800.0, 600.0);

/// A room with a board that has a card on it, which is seen as it is.
fn table(cx: &mut TestAppContext) -> (Room, Entity<Board>) {
    let room = Room::new();
    let board = room.board(&[rect("card0001", 100.0, 80.0, 200.0, 100.0)], cx);
    board.update(cx, |board, cx| {
        board.resize(SIZE, cx);
        board.with(cx, |hand| {
            hand.look_from(zoba_view::Camera::default());
            hand.pick(vec![path("card0001")]);
        });
    });
    (room, board)
}

/// Everything a board says from now on.
fn said(board: &Entity<Board>, cx: &mut TestAppContext) -> Rc<RefCell<Vec<Said>>> {
    let all = Rc::new(RefCell::new(Vec::new()));
    let own = Rc::clone(&all);
    cx.update(|cx| {
        cx.subscribe(board, move |_, said: &Said, _| {
            own.borrow_mut().push(said.clone());
        })
        .detach();
    });
    all
}

/// How often a board has something new for the panels, from now on.
fn news(board: &Entity<Board>, cx: &mut TestAppContext) -> Rc<RefCell<usize>> {
    let count = Rc::new(RefCell::new(0));
    let own = Rc::clone(&count);
    cx.update(|cx| {
        cx.observe(board, move |_, _| *own.borrow_mut() += 1)
            .detach();
    });
    count
}

fn left(design: &Design) -> Json {
    keys(design, "card0001")["x"].clone()
}

#[gpui_kit::test]
fn what_the_hand_does_reaches_the_design(cx: &mut TestAppContext) {
    let (_room, board) = table(cx);
    let design = board.read_with(cx, |board, _| board.design().clone());
    board.update(cx, |board, cx| {
        board.with(cx, |hand| hand.nudge((5.0, 0.0)));
        assert_eq!(left(&design), json!(105));
        assert_eq!(board.hand().picked(), [path("card0001")]);
        board.undo(cx);
        assert_eq!(left(&design), json!(100));
        board.redo(cx);
        assert_eq!(left(&design), json!(105));
        board.act(Act::Remove, cx);
    });
    assert!(
        design
            .now()
            .doc
            .layer(zoba_doc::testing::id("card0001"))
            .is_none()
    );
}

#[gpui_kit::test]
fn undo_gives_up_what_is_being_dragged(cx: &mut TestAppContext) {
    let (_room, board) = table(cx);
    let design = board.read_with(cx, |board, _| board.design().clone());
    board.update(cx, |board, cx| {
        let revision = design.now().revision;
        let none = Keys::default();
        board.with(cx, |hand| {
            hand.press(zoba_hand::Press {
                at: (150.0, 120.0),
                button: zoba_hand::Button::Left,
                clicks: 1,
                keys: none,
            });
            hand.drag((180.0, 120.0), none);
        });
        assert!(board.hand().is_busy());
        board.undo(cx);
        assert!(!board.hand().is_busy());
        assert_eq!(design.now().revision, revision);
    });
}

#[gpui_kit::test]
fn what_others_do_is_taken_in(cx: &mut TestAppContext) {
    let (_room, board) = table(cx);
    board.update(cx, |board, cx| {
        change(board.design(), &claude(), "card0001", &json!({"y": 300}));
        board.catch_up(cx);
        let card = board.doc().layer(zoba_doc::testing::id("card0001"));
        assert_eq!(card.unwrap().to_json()["y"], json!(300));
        assert_eq!(board.hand().picked(), [path("card0001")]);
        // Only that agent's change goes.
        board.with(cx, |hand| hand.nudge((1.0, 0.0)));
        board.take_back(&claude(), cx);
        let card = keys(board.design(), "card0001");
        assert_eq!((&card["x"], &card["y"]), (&json!(101), &json!(80)));
    });
}

#[gpui_kit::test]
fn who_has_nothing_to_take_back_is_said(cx: &mut TestAppContext) {
    let (_room, board) = table(cx);
    let said = said(&board, cx);
    board.update(cx, |board, cx| board.take_back(&claude(), cx));
    let words = "Claude has nothing left to take back here.".into();
    assert_eq!(*said.borrow(), [Said::Told(words)]);
}

#[gpui_kit::test]
fn what_is_made_by_hand_wins_over_what_came_meanwhile(cx: &mut TestAppContext) {
    let (_room, board) = table(cx);
    board.update(cx, |board, cx| {
        // The board hasn't heard of this yet.
        let own = json!({"x": 7, "opacity": 0.5});
        change(board.design(), &claude(), "card0001", &own);
        board.with(cx, |hand| hand.set("the place", &map(&json!({"x": 40}))));
        let card = keys(board.design(), "card0001");
        assert_eq!((&card["x"], &card["opacity"]), (&json!(40), &json!(0.5)));
    });
}

#[gpui_kit::test]
fn panels_hear_only_of_what_they_show(cx: &mut TestAppContext) {
    let (_room, board) = table(cx);
    cx.run_until_parked();
    let news = news(&board, cx);
    let turn = |cx: &mut TestAppContext| board.read_with(cx, |board, _| board.turn());
    let before = turn(cx);
    board.update(cx, |board, cx| {
        board.with(cx, |hand| hand.scroll((10.0, 4.0)));
        board.with(cx, |hand| hand.point((700.0, 500.0), Keys::default()));
    });
    assert_eq!(*news.borrow(), 0);
    // The canvas does show something else.
    assert_eq!(turn(cx), before + 2);
    board.update(cx, |board, cx| {
        board.with(cx, |hand| hand.zoom(2.0, (0.0, 0.0)));
    });
    assert_eq!(*news.borrow(), 1);
    board.update(cx, |board, cx| {
        board.with(cx, |hand| hand.pick(Vec::new()));
    });
    assert_eq!(*news.borrow(), 2);
}

#[gpui_kit::test]
fn a_page_with_many_screens_is_laid_out_beside_the_window(cx: &mut TestAppContext) {
    let room = Room::new();
    let screens: Vec<Json> = (0..10)
        .map(|at| {
            json!({
                "id": format!("screen{at:02}"), "type": "frame",
                "x": at * 500, "y": 0, "w": 400, "h": 800, "fill": "#FFF",
                "children": [{"type": "text", "text": "Bills"}]
            })
        })
        .collect();
    let board = room.board(&screens, cx);
    let mut shown = Shown::default();
    let ground = Color::rgb(1, 2, 3);
    let frame = Frame {
        scale: 1.0,
        caret: true,
        plays: false,
    };
    board.update(cx, |board, cx| {
        assert!(!board.is_ready());
        board.resize(SIZE, cx);
        board.paint(&mut shown, Inks::default(), ground, frame);
        assert!(shown.scene.is_none());
    });
    cx.run_until_parked();
    board.update(cx, |board, _| {
        assert!(board.is_ready());
        board.paint(&mut shown, Inks::default(), ground, frame);
        let scene = shown.scene.as_ref().unwrap();
        assert_eq!((scene.tops.len(), scene.ground), (10, ground));
        assert!(shown.marks.is_some());
        // All of it fits the first time it is seen.
        let seen = board.hand().camera().seen(SIZE);
        assert!(seen.x <= 0.0 && seen.right() >= 4900.0, "{seen:?}");
    });
}

#[gpui_kit::test]
fn agents_can_ask_what_is_selected(cx: &mut TestAppContext) {
    let (_room, board) = table(cx);
    board.update(cx, |board, cx| {
        let selection = board.design().selection();
        assert_eq!(selection.layers, [path("card0001")]);
        let view = selection.view.unwrap();
        assert!((view.w - 800.0).abs() < 1.0 && (view.zoom - 1.0).abs() < 1e-9);
        board.with(cx, |hand| hand.pick(Vec::new()));
        assert!(board.design().selection().layers.is_empty());
    });
}

#[gpui_kit::test]
fn who_works_where_is_shown_on_the_canvas(cx: &mut TestAppContext) {
    let (_room, board) = table(cx);
    let news = news(&board, cx);
    board.update(cx, |board, cx| {
        let on = vec![zoba_doc::testing::id("card0001")];
        board.design().work(&claude(), on, "Drawing a card");
        board.look_who_works(cx);
        assert_eq!(board.workers().len(), 1);
        board.look_who_works(cx);
    });
    assert_eq!(*news.borrow(), 1);
}

#[gpui_kit::test]
fn another_page_and_another_theme_change_nothing_in_the_design(cx: &mut TestAppContext) {
    let (_room, board) = table(cx);
    board.update(cx, |board, cx| {
        let from = board.design().now();
        let mut draft = zoba_doc::Draft::new(&from.doc);
        let axes = map(&json!({"mode": ["light", "dark"]}));
        draft.set_axes(&axes).unwrap();
        let ink = json!({"ink": {"light": "#111111", "dark": "#EEEEEE"}});
        draft.set_vars(&map(&ink)).unwrap();
        draft
            .update(&path("card0001"), &map(&json!({"fill": "$ink"})))
            .unwrap();
        let page = draft.add_page("Components", None);
        let doc = draft.finish().0;
        let what = "More to look at".into();
        let edit = Edit {
            from,
            doc,
            what,
            group: None,
            part_of: None,
        };
        board.design().commit(&Author::User, &edit).unwrap();
        board.catch_up(cx);
        let revision = board.design().now().revision;

        let color = |board: &Board| {
            let laid = board.hand().view().holder(&path("card0001")).unwrap();
            match &laid.node.fills[0].kind {
                zoba_doc::FillKind::Solid(color) => color.to_string(),
                other => panic!("{other:?}"),
            }
        };
        assert_eq!(color(board), "#111111");
        let dark = Theme([("mode".into(), "dark".into())].into());
        board.see_in(dark, cx);
        assert_eq!(color(board), "#EEEEEE");
        board.turn_to(page, cx);
        assert_eq!(board.hand().page(), page);
        assert_eq!(board.design().now().revision, revision);
    });
}

#[gpui_kit::test]
fn what_the_hand_asks_for_is_said(cx: &mut TestAppContext) {
    let (_room, board) = table(cx);
    let said = said(&board, cx);
    board.update(cx, |board, cx| {
        board.with(cx, |hand| {
            hand.take(Tool::Comment);
            hand.press(zoba_hand::Press {
                at: (150.0, 120.0),
                button: zoba_hand::Button::Left,
                clicks: 1,
                keys: Keys::default(),
            });
            hand.release((150.0, 120.0), Keys::default());
        });
        // Nothing can be pasted from words that aren't a design.
        board.with(cx, |hand| hand.paste("{", Spot::Usual, None));
    });
    let wanted = Said::Comment {
        on: zoba_doc::testing::id("card0001"),
        x: 50.0,
        y: 40.0,
    };
    assert_eq!(*said.borrow(), [wanted]);
}

#[gpui_kit::test]
fn a_board_knows_its_file(cx: &mut TestAppContext) {
    let (room, board) = table(cx);
    board.read_with(cx, |board, _| {
        assert_eq!(board.title(), "home.zob");
        assert_eq!(board.folder().as_deref(), Some(room.folder.as_path()));
        assert!(board.desk().engine().agents().is_empty());
    });
}
