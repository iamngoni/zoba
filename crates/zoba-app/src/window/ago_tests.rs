//
//  Zoba
//  ago_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use serde_json::json;
use zoba_doc::{Kept, testing::id};
use zoba_hand::Hand;

use super::*;
use crate::{
    board::Board,
    shots::Shot,
    testing::{claude, did, rect},
};

fn step(at: i64, name: Option<&str>) -> Step {
    Step {
        versions: 3..=3,
        at,
        by: Some(Author::User),
        what: "Moved a card".into(),
        name: name.map(Into::into),
    }
}

#[test]
fn a_copy_is_called_after_the_design_and_the_version() {
    let design = FilePath::new("/designs/dueo.zob");
    let name = |step: &Step, number: usize| {
        let path = copy_of(design, step, number);
        assert_eq!(path.parent(), design.parent());
        path.file_name().unwrap().to_string_lossy().into_owned()
    };
    let named = step(0, Some("Before 24/12: new home"));
    assert_eq!(name(&named, 1), "dueo, Before 24-12- new home.zob");
    assert_eq!(name(&named, 2), "dueo, Before 24-12- new home 2.zob");
    let at = jiff::civil::date(2026, 12, 4).at(9, 5, 0, 0);
    let at = at.to_zoned_datetime(TimeZone::system()).unwrap();
    let plain = step(at.timestamp().as_second(), None);
    assert_eq!(name(&plain, 1), "dueo, 4 December 09.05.zob");
}

#[test]
fn it_is_said_how_taking_back_went() {
    let kept = |count: usize| vec![Kept::Layer(id("one00000")); count];
    let said = |count: usize| {
        said(&Reverted {
            made: None,
            kept: kept(count),
        })
    };
    assert_eq!(said(0).0, "Nothing is left of that to take back.");
    let (words, is_bad) = said(1);
    assert!(is_bad && words.starts_with("All of that was changed since"));
}

#[test]
fn what_stayed_is_told_and_what_changed_is_shown() {
    let mut shot = Shot::blind();
    let far = rect("far00000", 9000.0, 9000.0, 50.0, 50.0);
    let design = shot.open("home.zob", &[rect("one00000", 0.0, 0.0, 50.0, 50.0), far]);
    let keys = json!({"w": 80, "h": 80, "radius": 9});
    did(&design, &claude(), "Made it bigger", "far00000", &keys);
    did(
        &design,
        &claude(),
        "Made it wide",
        "far00000",
        &json!({"w": 90, "radius": 1}),
    );
    let board = shot.board();
    shot.with(|_, _, cx| board.update(cx, Board::catch_up));
    shot.pick(&["one00000"]);
    shot.hand(Hand::show_picked);
    let is_seen =
        |shot: &mut Shot| shot.with(|_, _, cx| board.read(cx).seen().holds(9010.0, 9010.0));
    assert!(!is_seen(&mut shot));
    shot.click("history");
    shot.click(("change", 1_usize));
    shot.click("history/take");
    let own = shot.keys("far00000");
    assert_eq!((&own["h"], &own["w"]), (&json!(50), &json!(90)));
    assert!(shot.says(
        &format!("Took back “Made it bigger”. 2 things stayed, because they were changed since. {} undoes that.", crate::keys::shown("cmd-z"))
    ));
    assert!(is_seen(&mut shot));
    // What was changed only once goes, and only that stays which didn't.
    shot.click("history");
    shot.click(("change", 1_usize));
    assert_eq!(shot.label("history/title"), "Made it wide");
    shot.click("history/take");
    assert_eq!(shot.keys("far00000")["w"], 80);
}

#[test]
fn there_is_a_history_only_of_a_design() {
    let mut shot = Shot::blind();
    shot.with(|shell, window, cx| {
        shell.update(cx, |shell, cx| shell.open_history(None, window, cx));
    });
    assert!(!shot.has("shade"));
}
