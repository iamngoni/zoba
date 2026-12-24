//
//  Zoba
//  remarks_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use std::sync::Arc;

use gpui_kit::{Pixels, Point};
use serde_json::json;
use zoba_file::Comment;
use zoba_hand::{Tool, YOU};

use super::*;
use crate::{
    shots::Shot,
    testing::{claude, edit, rect, spot},
};

fn boxed() -> Shot {
    Shot::with_design(&[
        json!({"id": "box00000", "type": "frame", "w": 300, "h": 200,
        "fill": "#FFFFFF", "children": [rect("in000000", 20.0, 20.0, 60.0, 40.0)]}),
    ])
}

/// The middle of the canvas, which the frame is in.
fn middle(shot: &mut Shot) -> Point<Pixels> {
    shot.canvas().center()
}

/// The middle of a comment's mark, in the window.
fn mark(shot: &mut Shot, id: Id) -> Point<Pixels> {
    let own = shot.hand(|hand| hand.comment_place(Remark::Old(id)));
    shot.on_canvas(own.unwrap().center())
}

fn comments(shot: &mut Shot) -> Vec<Arc<Comment>> {
    shot.doc().comments().cloned().collect()
}

/// What is open about a comment.
fn open(shot: &mut Shot) -> Option<String> {
    shot.with(|shell, _, cx| {
        let own = shell.read(cx).remark.as_ref()?;
        let floats = shell.read(cx).floats().read(cx);
        assert!(floats.has(&own.key));
        Some(own.key.to_string())
    })
}

fn key(id: Id) -> String {
    key_of(Remark::Old(id)).to_string()
}

#[test]
fn a_comment_is_written_where_somebody_clicks() {
    let mut shot = boxed();
    let at = middle(&mut shot);
    shot.click("add/comments");
    assert!(shot.hand(|hand| *hand.tool() == Tool::Comment));
    shot.click_at(at);
    assert_eq!(open(&mut shot).as_deref(), Some("remark/new"));
    // It is beside its mark.
    assert!(shot.place("remark/send").left() > at.x);
    shot.write("Too empty");
    shot.press("enter");
    assert_eq!(open(&mut shot), None);
    let own = comments(&mut shot).remove(0);
    assert_eq!((&*own.first.by, &*own.first.text), (YOU, "Too empty"));
    assert_eq!(own.on.as_str(), "box00000");
    assert!((own.x.get() - 150.0).abs() < 1.0 && (own.y.get() - 100.0).abs() < 1.0);
    // The canvas has the keyboard.
    shot.press("cmd-z");
    assert!(comments(&mut shot).is_empty());
}

#[test]
fn what_is_typed_counts_unless_somebody_drops_it() {
    let mut shot = boxed();
    let (at, beside) = (middle(&mut shot), shot.canvas().origin + spot(6.0, 6.0));
    let begin = |shot: &mut Shot, words: &str| {
        shot.click("add/comments");
        shot.click_at(at);
        shot.write(words);
    };
    begin(&mut shot, "Wait");
    shot.press("escape");
    assert_eq!(open(&mut shot), None);
    assert!(comments(&mut shot).is_empty());
    begin(&mut shot, "  ");
    shot.click_at(beside);
    assert_eq!(open(&mut shot), None);
    assert!(comments(&mut shot).is_empty());
    begin(&mut shot, "Too empty");
    shot.click_at(beside);
    assert_eq!(open(&mut shot), None);
    let own = comments(&mut shot).remove(0);
    assert_eq!(&*own.first.text, "Too empty");
    // An answer as well, when somebody goes to another comment.
    let other = shot.remark("in000000", (5.0, 5.0), "Claude", "And this?");
    let first = mark(&mut shot, own.id);
    shot.click_at(first);
    assert_eq!(open(&mut shot), Some(key(own.id)));
    shot.write("Fill it");
    let second = mark(&mut shot, other);
    shot.click_at(second);
    assert_eq!(open(&mut shot), Some(key(other)));
    let doc = shot.doc();
    assert_eq!(&*doc.comment(own.id).unwrap().replies[0].text, "Fill it");
}

#[test]
fn a_second_click_closes_it() {
    let mut shot = boxed();
    let id = shot.remark("in000000", (5.0, 5.0), "Claude", "And this?");
    let at = mark(&mut shot, id);
    shot.click_at(at);
    assert_eq!(open(&mut shot), Some(key(id)));
    let at = mark(&mut shot, id);
    shot.click_at(at);
    assert_eq!(open(&mut shot), None);
    assert_eq!(shot.hand(|hand| hand.remark()), None);
    let line = SharedString::from(format!("comment.{id}"));
    shot.click(line.clone());
    assert_eq!(open(&mut shot), Some(key(id)));
    shot.click(line);
    assert_eq!(open(&mut shot), None);
}

#[test]
fn it_goes_along_with_the_page() {
    let mut shot = boxed();
    let id = shot.remark("in000000", (5.0, 5.0), "Claude", "And this?");
    let at = mark(&mut shot, id);
    shot.click_at(at);
    let before = shot.place("remark/send");
    let board = shot.board();
    shot.with(|_, _, cx| {
        board.update(cx, |board, cx| {
            board.with(cx, |hand| hand.scroll((40.0, 25.0)));
        });
    });
    let after = shot.place("remark/send");
    let moved = after.origin - before.origin;
    assert_eq!((moved.x.abs(), moved.y.abs()), (px(40.0), px(25.0)));
    // It stays where it is once its mark can't be seen any more.
    shot.with(|_, _, cx| {
        board.update(cx, |board, cx| {
            board.with(cx, |hand| hand.scroll((4000.0, 0.0)));
        });
    });
    assert_eq!(open(&mut shot), Some(key(id)));
    assert!(shot.has("remark/send"));
}

#[test]
fn it_closes_when_it_is_gone_or_elsewhere() {
    let mut shot = boxed();
    let design = shot.with(|shell, _, cx| {
        let board = shell.read(cx).board().unwrap();
        board.read(cx).design().clone()
    });
    let id = shot.remark("in000000", (5.0, 5.0), "Claude", "And this?");
    let line = SharedString::from(format!("comment.{id}"));
    shot.click(line.clone());
    shot.click("add/page");
    assert_eq!(open(&mut shot), None);
    // A click on it goes back to the page it is on.
    shot.click(line.clone());
    assert_eq!(open(&mut shot), Some(key(id)));
    let page = shot.doc().pages()[0].id;
    assert_eq!(shot.hand(|hand| hand.page()), page);
    // Claude thinks better of it.
    edit(&design, &claude(), |draft| draft.remove_comment(id));
    let board = shot.board();
    shot.with(|_, _, cx| board.update(cx, Board::catch_up));
    assert_eq!(open(&mut shot), None);
    assert!(!shot.has(line));
    // Another design in front.
    let id = shot.remark("in000000", (5.0, 5.0), "Claude", "And this?");
    shot.click(SharedString::from(format!("comment.{id}")));
    shot.write("Yes");
    shot.open("other.zob", &[]);
    assert_eq!(open(&mut shot), None);
    let own = design.now().doc.comment(id).unwrap().clone();
    assert_eq!(&*own.replies[0].text, "Yes");
}

#[test]
fn a_comment_on_something_hidden_can_be_read() {
    let mut shot = boxed();
    let id = shot.remark("in000000", (5.0, 5.0), "Claude", "And this?");
    shot.hand(|hand| {
        let keys = zoba_doc::testing::map(&json!({"hidden": true}));
        hand.edit("Hid it", |draft| {
            draft.update(&zoba_doc::testing::path("in000000"), &keys)
        })
    });
    shot.click(SharedString::from(format!("comment.{id}")));
    assert_eq!(open(&mut shot), Some(key(id)));
    let (own, canvas) = (shot.place("remark/send"), shot.canvas());
    assert!(canvas.contains(&own.center()));
    assert!(own.left() > canvas.center().x && own.top() < canvas.center().y);
}
