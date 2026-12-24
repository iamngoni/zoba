//
//  Zoba
//  thread_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use serde_json::json;
use zoba_hand::YOU;

use super::*;
use crate::{shots::Shot, testing::rect};

/// A design with a comment on it that is open.
fn asked(by: &str) -> (Shot, Id) {
    let mut shot = Shot::with_design(&[json!({"id": "box00000", "type": "frame", "w": 300,
        "h": 200, "fill": "#FFFFFF", "children": [rect("in000000", 20.0, 20.0, 60.0, 40.0)]})]);
    let id = shot.remark("in000000", (10.0, 20.0), by, "Is this too small?");
    shot.click(SharedString::from(format!("comment.{id}")));
    (shot, id)
}

fn comment(shot: &mut Shot, id: Id) -> Arc<Comment> {
    shot.doc().comment(id).unwrap().clone()
}

fn is_open(shot: &mut Shot) -> bool {
    shot.has("remark/send")
}

#[test]
fn times_are_written_to_the_second() {
    assert_eq!(written(1_800_000_000_499), "2027-01-15T08:00:00Z");
    assert_eq!(written(0), "1970-01-01T00:00:00Z");
    assert_eq!(written(i64::MAX), "1970-01-01T00:00:00Z");
}

#[test]
fn a_comment_is_answered() {
    let (mut shot, id) = asked("Claude");
    assert_eq!(
        shot.label(("remark", 0_usize)),
        "Claude: Is this too small?"
    );
    // Nothing isn't an answer.
    shot.press("enter");
    shot.click("remark/send");
    assert!(comment(&mut shot, id).replies.is_empty());
    shot.write("Yes.");
    shot.press("shift-enter");
    shot.write("A little");
    shot.press("enter");
    let own = comment(&mut shot, id);
    assert_eq!(&*own.replies[0].text, "Yes.\nA little");
    assert_eq!((&*own.replies[0].by, own.replies[0].agent), (YOU, false));
    assert_eq!(&*own.replies[0].at, "2027-01-15T08:00:00Z");
    // There can be more to say, with the button as well.
    assert!(is_open(&mut shot));
    assert_eq!(shot.label(("remark", 1_usize)), "You: Yes.\nA little");
    shot.write("48 at least");
    shot.click("remark/send");
    assert_eq!(comment(&mut shot, id).replies.len(), 2);
    // Esc leaves without what was typed.
    shot.write("Or");
    shot.press("escape");
    assert!(!is_open(&mut shot));
    assert_eq!(comment(&mut shot, id).replies.len(), 2);
    // What an agent has said stays what it is.
    shot.click(SharedString::from(format!("comment.{id}")));
    shot.click("remark/more");
    assert!(shot.says("Remove") && !shot.says("Change what it says"));
}

#[test]
fn somebody_changes_what_they_wrote() {
    let (mut shot, id) = asked(YOU);
    shot.click("remark/more");
    shot.choose("Change what it says");
    // All of it is selected.
    shot.write("Is this too big?");
    shot.press("enter");
    assert_eq!(&*comment(&mut shot, id).first.text, "Is this too big?");
    assert!(comment(&mut shot, id).replies.is_empty());
    assert!(is_open(&mut shot));
    // They think better of it, and are back at answering.
    shot.click("remark/more");
    shot.choose("Change what it says");
    shot.write("What is this?");
    shot.press("escape");
    assert!(is_open(&mut shot));
    assert_eq!(&*comment(&mut shot, id).first.text, "Is this too big?");
    shot.write("No");
    shot.press("enter");
    assert_eq!(&*comment(&mut shot, id).replies[0].text, "No");
    shot.press("escape");
    assert!(!is_open(&mut shot));
}

#[test]
fn it_is_dealt_with_opened_again_and_removed() {
    let (mut shot, id) = asked("Claude");
    assert_eq!(shot.label("remark/done"), "It is dealt with");
    shot.click("remark/done");
    assert!(comment(&mut shot, id).resolved);
    assert!(!is_open(&mut shot));
    shot.click(SharedString::from(format!("comment.{id}")));
    assert_eq!(shot.label("remark/done"), "Open it again");
    shot.click("remark/done");
    assert!(!comment(&mut shot, id).resolved);
    assert!(
        is_open(&mut shot),
        "there may be something to say about that"
    );
    shot.click("remark/more");
    shot.choose("Remove");
    assert!(shot.doc().comment(id).is_none());
    assert!(!is_open(&mut shot));
    // The canvas has the keyboard again, and ⌘Z is for what was done last.
    shot.press("cmd-z");
    assert!(shot.doc().comment(id).is_some());
}
