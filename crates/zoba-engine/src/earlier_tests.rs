//
//  Zoba
//  earlier_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for what a design was earlier.

use serde_json::json;
use zoba_file::Key;

use super::*;
use crate::testing::{Mac, USER, add, get, update};

fn x(design: &Design) -> serde_json::Value {
    get(&design.now().doc, "card0001", Key::X)
}

#[test]
fn the_history_lists_every_version() {
    let mac = Mac::new();
    let design = mac.create("bills.zob");
    for x in 1..=3 {
        mac.clock.advance(86_400_000);
        update(&design, &USER, "card0001", json!({"x": x}));
        mac.wait(2);
    }
    let numbers = |versions: &[Version]| -> Vec<u64> {
        versions.iter().map(|version| version.revision).collect()
    };
    let all = design.history(None, 100);
    assert_eq!(numbers(&all), [4, 3, 2, 1, 0]);
    assert_eq!(all[4].note, None);
    let note = all[0].note.as_ref().unwrap();
    assert_eq!((&note.by, &*note.what), (&USER, "Changed it"));
    assert_eq!(numbers(&design.history(Some(3), 2)), [2, 1]);

    let named = design.name_version(&USER, "Launch").unwrap();
    assert_eq!(design.named_versions(), [named]);
    assert_eq!(design.history(None, 1)[0].name.as_deref(), Some("Launch"));
    // It is all there after opening it again, and also once it is old.
    let mac = mac.crash();
    let design = mac.open("bills.zob");
    assert_eq!(numbers(&design.history(None, 100)), [4, 3, 2, 1, 0]);
    assert_eq!(numbers(&design.history(Some(4), 2)), [3, 2]);
    drop(design);
    mac.clock.advance(40 * 86_400_000);
    let mac = mac.crash();
    let design = mac.open("bills.zob");
    let all = design.history(None, 100);
    assert_eq!(numbers(&all), [4, 3, 2, 1, 0]);
    let known: Vec<bool> = all.iter().map(|version| version.note.is_some()).collect();
    assert_eq!(known, [true, false, false, false, false]);
    assert!(design.forget_name(4).unwrap());
    assert_eq!(design.named_versions(), []);
}

#[test]
fn the_latest_changes_of_a_layer_are_known() {
    let mac = Mac::new();
    let design = mac.create("bills.zob");
    let claude = Author::Agent {
        name: "Claude".into(),
        session: "one".into(),
    };
    let (card, title) = ("card0001".parse().unwrap(), "t1tle001".parse().unwrap());
    let revisions = |design: &Design, layers: &[Id], most: usize| -> Vec<u64> {
        let all = design.changes_of(layers, most);
        all.iter().map(|note| note.revision).collect()
    };
    update(&design, &claude, "card0001", json!({"x": 10}));
    mac.clock.advance(86_400_000);
    update(&design, &USER, "t1tle001", json!({"text": "Water"}));
    update(&design, &USER, "card0001", json!({"x": 20}));
    assert_eq!(revisions(&design, &[card], 9), [4, 2, 1]);
    assert_eq!(revisions(&design, &[title], 9), [3, 1]);
    assert_eq!(revisions(&design, &[card, title], 2), [4, 3]);
    let latest = design.changes_of(&[card], 9);
    assert_eq!((&latest[0].by, &latest[1].by), (&USER, &claude));
    // The same is read from the history after opening it again, also what was
    // written another day.
    design.save().unwrap();
    drop(design);
    let mac = mac.crash();
    let design = mac.open("bills.zob");
    assert_eq!(revisions(&design, &[card], 9), [4, 2, 1]);
    update(&design, &USER, "card0001", json!({"x": 30}));
    assert_eq!(revisions(&design, &[card], 9), [5, 4, 2, 1]);
    assert_eq!(revisions(&design, &[card], 3), [5, 4, 2]);
    let nobody = "n0b0dy01".parse().unwrap();
    assert!(revisions(&design, &[nobody], 9).is_empty());
}

#[test]
fn an_old_version_can_be_had_and_put_back() {
    let mac = Mac::new();
    let design = mac.create("bills.zob");
    update(&design, &USER, "card0001", json!({"x": 10}));
    assert_eq!(get(&design.version(1).unwrap(), "card0001", Key::X), 5);
    assert_eq!(design.version(2).unwrap(), design.now().doc);
    assert_eq!(design.version(9), Err(Lost::Gone(9)));
    let done = design.restore(&USER, 1).unwrap();
    assert_eq!(done.now.revision, 3);
    assert_eq!(&*done.made.unwrap().note.what, "Went back to version 1");
    assert_eq!(x(&design), json!(5));
    // It is so already.
    assert!(design.restore(&USER, 1).unwrap().made.is_none());
    design.undo(&USER).unwrap();
    assert_eq!(x(&design), json!(10));
    let gone = design.restore(&USER, 9);
    assert!(matches!(gone, Err(NotMade::Failed(Lost::Gone(9)))));
    design.name_version_at(&USER, 1, "Launch").unwrap();
    let made = design.restore(&USER, 1).unwrap().made.unwrap();
    assert_eq!(&*made.note.what, "Went back to “Launch”");
}

#[test]
fn two_versions_can_be_had_at_once() {
    let mac = Mac::new();
    let design = mac.create("bills.zob");
    for x in [10, 20, 30] {
        update(&design, &USER, "card0001", json!({"x": x}));
    }
    let at = |doc: &Document| get(doc, "card0001", Key::X);
    let (before, after) = design.versions(2, 4).unwrap();
    assert_eq!((at(&before), at(&after)), (json!(10), json!(30)));
    assert_eq!(after, design.now().doc);
    // What didn't change is the same thing in both.
    let delta = Delta::between(&before, &after);
    assert_eq!(delta.layers().count(), 1);
    let (one, same) = design.versions(3, 3).unwrap();
    assert_eq!((at(&one), at(&same)), (json!(20), json!(20)));
    assert_eq!(design.versions(2, 9), Err(Lost::Gone(9)));
    assert_eq!(design.versions(8, 9), Err(Lost::Gone(8)));
}

#[test]
fn one_change_can_be_taken_back_from_the_middle() {
    let mac = Mac::new();
    let design = mac.create("bills.zob");
    let claude = mac.engine.join("Claude");
    let text = || get(&design.now().doc, "t1tle001", Key::Text);
    update(&design, claude.author(), "card0001", json!({"x": 10}));
    update(&design, &USER, "t1tle001", json!({"text": "Water"}));
    mac.heard();

    let done = design.revert(&USER, 2..=2).unwrap();
    let made = done.made.unwrap();
    assert_eq!(&*made.note.what, "Took back “Changed it”");
    assert_eq!(done.kept, []);
    // What was done since stays.
    assert_eq!((x(&design), text()), (json!(5), json!("Water")));
    assert_eq!(mac.heard(), ["bills is 4 by the user"]);
    // It is a step like any other.
    let undone = design.undo(&USER).unwrap();
    assert_eq!(&*undone.made.note.says(), "Brought back “Changed it”");
    assert_eq!(x(&design), json!(10));

    // Several in a row go together.
    update(&design, &USER, "t1tle001", json!({"text": "Gas"}));
    design.revert(&USER, 2..=3).unwrap();
    assert_eq!((x(&design), text()), (json!(5), json!("Gas")));
    let again = design.revert(&USER, 2..=2).unwrap();
    assert!(again.made.is_none());
    let gone = |steps| matches!(design.revert(&USER, steps), Err(NotMade::Failed(_)));
    assert!(gone(0..=0) && gone(7..=99) && gone(1..=u64::MAX));
}

#[test]
fn what_somebody_changed_since_stays_when_a_change_is_taken_back() {
    let mac = Mac::new();
    let design = mac.create("bills.zob");
    let layer = json!({"id": "note0001", "type": "note", "text": "One", "x": 100});
    add(&design, &USER, layer);
    update(&design, &USER, "note0001", json!({"text": "Two"}));
    update(&design, &USER, "card0001", json!({"x": 10, "y": 7}));
    update(&design, &USER, "card0001", json!({"x": 20}));
    let note = "note0001".parse().unwrap();
    // A layer that somebody worked on isn't thrown away.
    let done = design.revert(&USER, 2..=2).unwrap();
    assert!(done.made.is_none());
    assert_eq!(done.kept, [Kept::Layer(note)]);
    let done = design.revert(&USER, 4..=4).unwrap();
    let card = "card0001".parse().unwrap();
    assert_eq!(done.kept, [Kept::Key(card, Key::X)]);
    let doc = design.now().doc;
    assert_eq!(get(&doc, "card0001", Key::X), json!(20));
    assert_ne!(get(&doc, "card0001", Key::Y), json!(7));
}

#[test]
fn any_version_can_have_a_name() {
    let mac = Mac::new();
    let design = mac.create("bills.zob");
    for x in [10, 20] {
        update(&design, &USER, "card0001", json!({"x": x}));
    }
    let named = design.name_version_at(&USER, 2, "Before").unwrap();
    assert_eq!((named.revision, &*named.name), (2, "Before"));
    let names = |design: &Design| -> Vec<Option<String>> {
        let all = design.history(None, 9).into_iter();
        all.map(|own| own.name.map(|own| own.to_string())).collect()
    };
    let before = Some("Before".to_owned());
    assert_eq!(names(&design), [None, before, None, None]);
    // The same version can get another one.
    design.name_version_at(&USER, 2, "Small").unwrap();
    assert_eq!(names(&design)[1].as_deref(), Some("Small"));
    assert_eq!(design.named_versions().len(), 1);
    assert!(design.name_version_at(&USER, 9, "Nothing").is_err());
    // It stays for good, also when the days around it are gone.
    design.save().unwrap();
    drop(design);
    mac.clock.advance(400 * 86_400_000);
    let mac = mac.crash();
    let design = mac.open("bills.zob");
    let old = design.version(2).unwrap();
    assert_eq!(get(&old, "card0001", Key::X), json!(10));
}
