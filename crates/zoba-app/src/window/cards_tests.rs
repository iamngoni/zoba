//
//  Zoba
//  cards_tests.rs
//
//  Created by Ngonidzashe Mangudya on 26/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use std::fs;

use serde_json::json;

use super::*;
use crate::{
    keys,
    shots::Shot,
    testing::{change, claude, rect},
};

/// How many designs on the start screen have a picture.
fn covers(shot: &mut Shot) -> usize {
    shot.with(|shell, _, cx| shell.read(cx).home.read(cx).covers())
}

/// The designs there are, by the names of their files.
fn files(shot: &Shot) -> Vec<String> {
    let all = fs::read_dir(&shot.room.folder).unwrap();
    let all = all.map(|own| own.unwrap().path());
    let designs = all.filter(|own| own.extension().is_some_and(|own| own == "zob"));
    let mut names: Vec<String> = designs.map(|own| name_of(&own)).collect();
    names.sort();
    names
}

#[test]
fn a_copy_is_a_design_of_its_own() {
    let mut shot = Shot::at_home(&["bills.zob"]);
    shot.room.clock.advance(60_000);
    shot.choose_for("bills.zob", "Duplicate");
    let words = shot.message().unwrap();
    assert_eq!(words, "Copied to bills copy.zob.");
    assert_eq!(shot.cards(), ["bills copy.zob", "bills.zob"]);
    assert_eq!(files(&shot), ["bills copy.zob", "bills.zob"]);
    assert_eq!(covers(&mut shot), 2, "it looks the same");
    assert!(!shot.has("tab/0"));
    // It is one click away.
    shot.click("message/offer");
    assert_eq!(shot.label("tab/0"), "bills copy.zob");
    assert_eq!(shot.message(), None);
}

#[test]
fn a_path_can_be_given_to_somebody() {
    let mut shot = Shot::at_home(&["bills.zob"]);
    shot.choose_for("bills.zob", "Copy path");
    let words = shot.message().unwrap();
    assert_eq!(words, "Copied the path of bills.zob.");
    let copied = shot.with(|_, _, cx| cx.read_from_clipboard().unwrap().text().unwrap());
    let own = shot.room.folder.join("bills.zob");
    assert_eq!(copied, own.to_string_lossy());
}

#[test]
fn a_design_leaves_the_list_and_comes_back() {
    let mut shot = Shot::at_home(&["bills.zob", "rent.zob"]);
    shot.choose_for("bills.zob", "Remove from this list");
    let words = shot.message().unwrap();
    assert_eq!(
        words,
        "bills.zob is off this list. The file is still where it was."
    );
    assert_eq!(shot.cards(), ["rent.zob"]);
    assert_eq!(files(&shot), ["bills.zob", "rent.zob"]);
    shot.click("message/offer");
    assert_eq!(shot.message().unwrap(), "bills.zob is back.");
    assert_eq!(shot.cards(), ["rent.zob", "bills.zob"]);
    // The keyboard does the same.
    shot.choose_for("rent.zob", "Remove from this list");
    shot.press("cmd-z");
    assert_eq!(shot.cards(), ["rent.zob", "bills.zob"]);
}

#[test]
fn a_design_goes_to_the_trash_and_comes_back() {
    let mut shot = Shot::at_home(&["bills.zob", "rent.zob"]);
    let before = fs::read(shot.room.folder.join("bills.zob")).unwrap();
    shot.choose_for("bills.zob", keys::THROW_AWAY);
    assert_eq!(shot.message().unwrap(), format!("bills.zob is in {TRASH}."));
    assert_eq!(shot.cards(), ["rent.zob"]);
    assert_eq!(files(&shot), ["rent.zob"]);
    shot.click("message/offer");
    assert_eq!(shot.message().unwrap(), "bills.zob is back.");
    assert_eq!(shot.cards(), ["rent.zob", "bills.zob"]);
    let after = fs::read(shot.room.folder.join("bills.zob")).unwrap();
    assert_eq!(before, after);
    assert_eq!(covers(&mut shot), 2);
    // It can be opened as before.
    let bills = shot.card("bills.zob");
    shot.click(bills);
    assert_eq!(shot.label("tab/0"), "bills.zob");
}

#[test]
fn what_went_last_comes_back_first() {
    let mut shot = Shot::at_home(&["one.zob", "two.zob", "three.zob"]);
    shot.choose_for("one.zob", keys::THROW_AWAY);
    shot.choose_for("two.zob", "Remove from this list");
    shot.choose_for("three.zob", keys::THROW_AWAY);
    assert_eq!(shot.cards(), Vec::<String>::new());
    shot.press("cmd-z");
    assert_eq!(shot.cards(), ["three.zob"]);
    shot.press("cmd-z");
    assert_eq!(shot.cards(), ["three.zob", "two.zob"]);
    shot.press("cmd-z");
    assert_eq!(shot.cards(), ["three.zob", "two.zob", "one.zob"]);
    // There is nothing left to bring back.
    shot.press("cmd-z");
    assert_eq!(shot.cards(), ["three.zob", "two.zob", "one.zob"]);
}

#[test]
fn an_open_design_is_saved_and_closed_first() {
    let mut shot = Shot::blind();
    let layer = rect("one00000", 0.0, 0.0, 50.0, 50.0);
    for name in ["bills.zob", "rent.zob"] {
        shot.open(name, std::slice::from_ref(&layer));
    }
    shot.click("tab/0");
    shot.pick(&["one00000"]);
    shot.press("right right right");
    shot.click("tab/home");
    shot.choose_for("bills.zob", keys::THROW_AWAY);
    assert_eq!(shot.label("tab/0"), "rent.zob");
    assert!(!shot.has("tab/1"));
    assert!(shot.has("home/new"), "the start screen stays in front");
    assert_eq!(shot.room.desk.engine().designs().len(), 1);
    shot.press("cmd-z");
    let bills = shot.card("bills.zob");
    shot.click(bills);
    assert_eq!(shot.keys("one00000")["x"], json!(3));
}

#[test]
fn an_open_design_keeps_its_tab_with_another_name() {
    let mut shot = Shot::blind();
    shot.open("bills.zob", &[rect("one00000", 0.0, 0.0, 50.0, 50.0)]);
    shot.pick(&["one00000"]);
    shot.press("right");
    shot.click("tab/home");
    shot.choose_for("bills.zob", "Rename");
    shot.write("rent");
    shot.press("enter");
    assert_eq!(shot.label("tab/0"), "rent.zob");
    assert_eq!(shot.cards(), ["rent.zob"]);
    assert_eq!(covers(&mut shot), 1);
    shot.click("tab/0");
    assert_eq!(shot.keys("one00000")["x"], json!(1));
    // What was done before can still be undone.
    shot.press("cmd-z");
    assert_eq!(shot.keys("one00000")["x"], json!(null));
}

#[test]
fn an_agent_that_works_in_a_design_loses_nothing() {
    let mut shot = Shot::at_home(&["bills.zob"]);
    let engine = shot.room.desk.engine().clone();
    let path = shot.room.folder.join("bills.zob");
    let own = engine.open(&path, &claude()).unwrap();
    change(&own, &claude(), "one00000", &json!({"x": 7}));
    shot.settle();
    assert!(!shot.has("tab/0"));
    shot.choose_for("bills.zob", keys::THROW_AWAY);
    assert_eq!(engine.designs(), []);
    assert_eq!(shot.cards(), Vec::<String>::new());
    shot.press("cmd-z");
    let bills = shot.card("bills.zob");
    shot.click(bills);
    assert_eq!(shot.keys("one00000")["x"], json!(7));
}

#[test]
fn a_name_that_another_file_has_stays_free_for_it() {
    let mut shot = Shot::at_home(&["bills.zob", "rent.zob"]);
    shot.choose_for("bills.zob", "Rename");
    shot.write("rent");
    shot.press("enter");
    assert_eq!(
        shot.message().unwrap(),
        "bills.zob keeps its name: there is another rent.zob already."
    );
    assert_eq!(shot.cards(), ["rent.zob", "bills.zob"]);
    // Dots alone are no name.
    shot.choose_for("bills.zob", "Rename");
    shot.write("..");
    shot.press("enter");
    let words = shot.message().unwrap();
    assert!(words.starts_with("bills.zob keeps its name: "), "{words}");
}

#[test]
fn says_why_a_design_that_is_gone_cannot_go() {
    let mut shot = Shot::at_home(&["bills.zob"]);
    let path = shot.room.folder.join("bills.zob");
    let away = shot.room.folder.join("away");
    for (label, start) in [
        ("Duplicate", "bills.zob wasn't copied: "),
        (keys::THROW_AWAY, "bills.zob stays: "),
    ] {
        let bills = shot.card("bills.zob");
        shot.click_right(bills);
        // Somebody is quicker, in the Finder.
        fs::rename(&path, &away).unwrap();
        shot.choose(label);
        let words = shot.message().unwrap();
        assert_eq!(words, format!("{start}its file isn't there any more."));
        assert_eq!(shot.cards(), Vec::<String>::new());
        fs::rename(&away, &path).unwrap();
        shot.with(|shell, _, cx| {
            let home = shell.read(cx).home.clone();
            home.update(cx, Home::refresh);
        });
    }
}

#[test]
fn another_file_in_its_place_stays() {
    let mut shot = Shot::at_home(&["bills.zob"]);
    let path = shot.room.folder.join("bills.zob");
    shot.choose_for("bills.zob", keys::THROW_AWAY);
    fs::write(&path, "another").unwrap();
    shot.press("cmd-z");
    assert_eq!(
        shot.message().unwrap(),
        "bills.zob can't come back: there is another bills.zob already."
    );
    assert_eq!(fs::read_to_string(&path).unwrap(), "another");
    // Once that is out of the way, it can.
    fs::remove_file(&path).unwrap();
    shot.press("cmd-z");
    assert_eq!(shot.message().unwrap(), "bills.zob is back.");
    assert_eq!(shot.cards(), ["bills.zob"]);
}

#[test]
fn what_is_not_in_the_trash_any_more_is_gone() {
    let mut shot = Shot::at_home(&["bills.zob", "rent.zob"]);
    shot.choose_for("rent.zob", "Remove from this list");
    shot.choose_for("bills.zob", keys::THROW_AWAY);
    let trash = shot.with(|shell, _, _| shell.clone());
    let bin = shot.with(|_, _, cx| match &trash.read(cx).gone[..] {
        [.., Gone::Thrown(own)] => own.clone(),
        other => panic!("{other:?}"),
    });
    shot.room.desk.engine().put_back(&bin).unwrap();
    fs::remove_file(&bin.path).unwrap();
    shot.press("cmd-z");
    assert_eq!(
        shot.message().unwrap(),
        format!("bills.zob isn't in {TRASH} any more.")
    );
    // The one before can still come back.
    shot.press("cmd-z");
    assert_eq!(shot.cards(), ["rent.zob"]);
}
