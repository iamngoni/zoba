//
//  Zoba
//  design_tests.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for an open design and its file.

use std::fs;

use serde_json::json;
use zoba_file::Key;

use super::*;
use crate::testing::{Mac, USER, add, change_file, edit, get, update};

fn x(design: &Design) -> serde_json::Value {
    get(&design.now().doc, "card0001", Key::X)
}

#[test]
fn an_edit_can_be_named_after_what_it_did() {
    let mac = Mac::new();
    let design = mac.create("bills.zob");
    let claude = mac.engine.join("Claude");
    let mut tries = 0;
    let done = design.edit_as(&USER, |now| {
        tries += 1;
        if tries == 1 {
            // Somebody else is a little faster.
            update(&design, claude.author(), "card0001", json!({"x": 7}));
        }
        let mut draft = zoba_doc::Draft::new(&now.doc);
        let keys = zoba_doc::testing::map(&json!({"x": 10 * tries}));
        draft.update(&zoba_doc::testing::path("card0001"), &keys)?;
        let what = format!("Moved it to {}", 10 * tries);
        Ok::<_, zoba_doc::EditError>((draft.finish().0, what.into()))
    });
    let made = done.unwrap().made.unwrap();
    // It is made again on what is there now, and so is its name.
    assert_eq!((tries, &*made.note.what), (2, "Moved it to 20"));
    assert_eq!(x(&design), json!(20));
    let failed = design.edit_as(&USER, |_| Err("no"));
    assert!(matches!(failed, Err(NotMade::Failed("no"))));
}

#[test]
fn saves_two_seconds_after_the_last_change() {
    let mac = Mac::new();
    let design = mac.create("bills.zob");
    update(&design, &USER, "card0001", json!({"x": 10}));
    mac.wait(1);
    assert!(!design.is_saved());
    assert!(mac.read("bills.zob").contains("\"x\":5"));
    mac.wait(1);
    assert!(design.is_saved());
    assert!(mac.read("bills.zob").contains("\"x\":10"));
    assert_eq!(mac.heard(), ["bills is 2 by the user", "saved bills"]);
    // Nothing more is written while nothing changes.
    mac.wait(60);
    assert_eq!(mac.heard(), Vec::<String>::new());
}

#[test]
fn saves_within_ten_seconds_while_changes_keep_coming() {
    let mac = Mac::new();
    let design = mac.create("bills.zob");
    let mut saves = 0;
    for x in 1..=20 {
        update(&design, &USER, "card0001", json!({"x": x + 100}));
        mac.wait(1);
        saves += mac
            .heard()
            .iter()
            .filter(|word| word.starts_with("saved"))
            .count();
    }
    assert_eq!(saves, 2);
}

#[test]
fn a_change_that_is_taken_back_writes_nothing() {
    let mac = Mac::new();
    let design = mac.create("bills.zob");
    let before = fs::metadata(design.path()).unwrap().modified().unwrap();
    update(&design, &USER, "card0001", json!({"x": 10}));
    design.undo(&USER).unwrap();
    mac.wait(2);
    assert!(design.is_saved());
    let after = fs::metadata(design.path()).unwrap().modified().unwrap();
    assert_eq!(before, after);
}

#[test]
fn takes_in_what_another_program_writes() {
    let mac = Mac::new();
    let design = mac.create("bills.zob");
    update(&design, &USER, "t1tle001", json!({"text": "Rent, January"}));
    change_file(&design.path(), "\"x\":5", "\"x\":77");
    mac.wait(2);
    assert_eq!(x(&design), json!(77));
    assert_eq!(
        mac.heard(),
        [
            "bills is 2 by the user",
            "bills is 3 by another program",
            "saved bills"
        ]
    );
    let file = mac.read("bills.zob");
    assert!(file.contains("\"x\":77") && file.contains("Rent, January"));
    // Without a change of ours, it is noticed all the same, and the file
    // stays as it is.
    change_file(&design.path(), "\"x\":77", "\"x\":78");
    mac.wait(1);
    assert_eq!(x(&design), json!(77));
    mac.wait(1);
    assert_eq!(x(&design), json!(78));
    assert!(design.is_saved());
    assert_eq!(design.notices(), []);
}

#[test]
fn tells_when_both_changed_the_same_thing() {
    let mac = Mac::new();
    let design = mac.create("bills.zob");
    update(&design, &USER, "card0001", json!({"x": 10}));
    change_file(&design.path(), "\"x\":5", "\"x\":77");
    design.save().unwrap();
    assert_eq!(x(&design), json!(10));
    let notices = design.notices();
    assert!(matches!(&notices[..], [Notice::Merged(kept)] if kept.len() == 1));
    assert_eq!(design.notices(), []);
    let theirs = design.version(3).unwrap();
    assert_eq!(get(&theirs, "card0001", Key::X), json!(77));
}

#[test]
fn leaves_a_git_conflict_alone_until_it_is_resolved() {
    let mac = Mac::new();
    let design = mac.create("bills.zob");
    let clean = mac.read("bills.zob");
    let conflict =
        format!("{clean}<<<<<<< HEAD\n{{\"a\":1}}\n=======\n{{\"a\":2}}\n>>>>>>> main\n");
    fs::write(design.path(), &conflict).unwrap();
    update(&design, &USER, "card0001", json!({"x": 10}));
    mac.wait(2);
    assert_eq!(mac.read("bills.zob"), conflict);
    let troubles = design.troubles();
    assert_eq!(
        troubles,
        [Trouble::Unreadable("git left a conflict in it".into())]
    );
    assert_eq!(design.save(), Err(troubles[0].clone()));
    assert!(mac.heard().contains(&"trouble bills".to_owned()));
    fs::write(design.path(), &clean).unwrap();
    mac.wait(10);
    assert_eq!(design.troubles(), []);
    assert!(design.is_saved());
    assert!(mac.read("bills.zob").contains("\"x\":10"));
}

#[test]
fn what_is_no_design_can_be_written_over_on_purpose() {
    let mac = Mac::new();
    let design = mac.create("bills.zob");
    for (wrong, why) in [
        ("shopping list", "first line"),
        (
            "{\"zob\":99,\"id\":\"d3s1gn01\",\"name\":\"Later\"}\n",
            "newer",
        ),
    ] {
        fs::write(design.path(), wrong).unwrap();
        mac.wait(2);
        let troubles = design.troubles();
        assert_eq!(troubles.len(), 1);
        assert!(troubles[0].to_string().contains(why), "{}", troubles[0]);
        design.save_over().unwrap();
        assert_eq!(design.troubles(), []);
        assert!(mac.read("bills.zob").contains("card0001"));
    }
}

#[test]
fn follows_a_file_that_is_moved() {
    let mac = Mac::new();
    let design = mac.create("bills.zob");
    fs::rename(design.path(), mac.at("rent.zob")).unwrap();
    mac.wait(2);
    assert_eq!(design.path(), mac.at("rent.zob"));
    assert_eq!(mac.heard(), ["moved rent"]);
    update(&design, &USER, "card0001", json!({"x": 10}));
    mac.wait(2);
    assert!(!mac.at("bills.zob").exists());
    assert!(mac.read("rent.zob").contains("\"x\":10"));
    // The history went along.
    let mac = mac.crash();
    let design = mac.open("rent.zob");
    design.undo(&USER).unwrap();
    assert_eq!(x(&design), json!(5));
    assert_eq!(mac.engine.recent().len(), 1);
}

#[test]
fn a_file_is_moved_with_its_libraries() {
    let mac = Mac::new();
    let kit = mac.create("kit.zob");
    let design = mac.create("bills.zob");
    let link = |draft: &mut zoba_doc::Draft| draft.add_library("kit", "kit.zob");
    crate::testing::edit(&design, &USER, link).unwrap();
    update(&design, &USER, "card0001", json!({"x": 10}));
    fs::create_dir(mac.at("deep")).unwrap();
    design.move_to(&mac.at("deep/rent.zob")).unwrap();
    assert_eq!(design.path(), mac.at("deep/rent.zob"));
    assert!(!mac.at("bills.zob").exists());
    let doc = design.now().doc;
    assert_eq!(&*doc.libraries()[0].file, "../kit.zob");
    assert!(doc.linked().contains_key("kit"));
    // The user's last change is still the one to undo.
    design.undo(&USER).unwrap();
    assert_eq!(x(&design), json!(5));
    // Nothing happens to what can't be moved.
    let why = design.move_to(&mac.at("gone/rent.zob")).unwrap_err();
    assert!(why.to_string().contains("can't be saved"), "{why}");
    assert_eq!(design.path(), mac.at("deep/rent.zob"));
    design.save().unwrap();
    assert!(mac.read("deep/rent.zob").contains("../kit.zob"));
    drop(kit);
}

#[test]
fn a_deleted_file_stays_deleted_until_it_is_saved_on_purpose() {
    let mac = Mac::new();
    let design = mac.create("bills.zob");
    fs::remove_file(design.path()).unwrap();
    update(&design, &USER, "card0001", json!({"x": 10}));
    mac.wait(2);
    mac.wait(20);
    assert!(!design.path().exists());
    assert_eq!(design.troubles(), [Trouble::Gone]);
    design.save().unwrap();
    assert!(mac.read("bills.zob").contains("\"x\":10"));
    assert_eq!(design.troubles(), []);
    // Also when nothing had changed.
    fs::remove_file(design.path()).unwrap();
    mac.wait(2);
    assert_eq!(design.troubles(), [Trouble::Gone]);
    design.save().unwrap();
    assert!(design.path().exists());
}

#[test]
fn a_save_that_goes_wrong_is_tried_again() {
    let mac = Mac::new();
    let design = mac.create("bills.zob");
    let lock = |flag: &str| {
        let done = std::process::Command::new("chflags")
            .arg(flag)
            .arg(design.path())
            .status();
        assert!(done.unwrap().success());
    };
    lock("uchg");
    update(&design, &USER, "card0001", json!({"x": 10}));
    mac.wait(2);
    let troubles = design.troubles();
    assert_eq!(
        troubles,
        [Trouble::Unsaved("it is locked in Finder".into())]
    );
    lock("nouchg");
    mac.wait(4);
    assert_eq!(design.troubles(), troubles, "only every ten seconds");
    mac.wait(6);
    assert_eq!(design.troubles(), []);
    assert!(design.is_saved());
}

#[test]
fn says_when_the_history_cannot_be_written() {
    let mac = Mac::new();
    let design = mac.create("bills.zob");
    let history = mac.folder.path().join("Zoba/History");
    let aside = history.with_file_name("aside");
    fs::rename(&history, &aside).unwrap();
    fs::write(&history, "in the way").unwrap();
    mac.clock.advance(86_400_000);
    update(&design, &USER, "card0001", json!({"x": 10}));
    mac.wait(2);
    assert!(matches!(
        &design.troubles()[..],
        [Trouble::NoHistory(_), ..]
    ));
    assert!(design.is_saved(), "the file is written all the same");
    fs::remove_file(&history).unwrap();
    fs::rename(&aside, &history).unwrap();
    mac.wait(2);
    let is_history = |trouble: &Trouble| matches!(trouble, Trouble::NoHistory(_));
    assert!(!design.troubles().iter().any(is_history));
    // Where copies are listed is in there too, and that is tried less often.
    mac.wait(600);
    assert_eq!(design.troubles(), []);
}

#[test]
fn an_edit_is_made_again_when_somebody_was_quicker() {
    let mac = Mac::new();
    let design = mac.create("bills.zob");
    let claude = mac.engine.join("Claude");
    let mut tries = 0;
    let done = design.edit(claude.author(), "Moved it", |now| {
        tries += 1;
        if tries == 1 {
            // The user drags the card at this very moment.
            update(&design, &USER, "card0001", json!({"x": 50}));
        }
        let at = get(&now.doc, "card0001", Key::X).as_i64().unwrap();
        let mut draft = zoba_doc::Draft::new(&now.doc);
        let keys = json!({"x": at + 1});
        draft.update(&"card0001".parse().unwrap(), keys.as_object().unwrap())?;
        Ok::<_, zoba_doc::EditError>(draft.finish().0)
    });
    assert_eq!(done.unwrap().now.revision, 3);
    assert_eq!((tries, x(&design)), (2, json!(51)));
}

#[test]
fn an_edit_gives_up_when_others_never_stop() {
    let mac = Mac::new();
    let design = mac.create("bills.zob");
    let claude = mac.engine.join("Claude");
    let mut tries = 0;
    let done = design.edit(claude.author(), "Moved it", |now| {
        tries += 1;
        update(&design, &USER, "card0001", json!({"x": 50 + tries}));
        let mut draft = zoba_doc::Draft::new(&now.doc);
        let keys = json!({"x": 1});
        draft.update(&"card0001".parse().unwrap(), keys.as_object().unwrap())?;
        Ok::<_, zoba_doc::EditError>(draft.finish().0)
    });
    assert!(matches!(done, Err(NotMade::Stopped(Stopped::Stale))));
    assert_eq!((tries, x(&design)), (5, json!(55)));
    // One that doesn't work out isn't tried again.
    let mut tries = 0;
    let done = edit(&design, claude.author(), |draft| {
        tries += 1;
        draft.remove(&"n0thing1".parse().unwrap(), zoba_doc::Users::Refuse)
    });
    assert!(matches!(done, Err(NotMade::Failed(_))));
    assert_eq!(tries, 1);
}

#[test]
fn undo_goes_through_the_design() {
    let mac = Mac::new();
    let design = mac.create("bills.zob");
    let claude = mac.engine.join("Claude");
    update(&design, claude.author(), "card0001", json!({"x": 10}));
    let [undo, redo] = design.next_steps(claude.author());
    assert_eq!((undo.as_deref(), redo), (Some("Changed it"), None));
    mac.heard();
    design.undo(claude.author()).unwrap();
    assert_eq!(x(&design), json!(5));
    design.redo(claude.author()).unwrap();
    assert_eq!(x(&design), json!(10));
    design.take_back(&USER, claude.author()).unwrap();
    assert_eq!(x(&design), json!(5));
    assert!(design.undo(claude.author()).is_none());
    let news = design.look(claude.author()).unwrap();
    assert_eq!(news.changes.len(), 1);
    assert_eq!(
        mac.heard(),
        [
            "bills is 3 by Claude",
            "bills is 4 by Claude",
            "bills is 5 by the user"
        ]
    );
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
    let old = design.version(1).unwrap();
    assert_eq!(design.version(2).unwrap(), design.now().doc);
    assert_eq!(design.version(9), Err(Lost::Gone(9)));
    let done = design.edit(&USER, "Went back", |_| Ok::<_, ()>(old.clone()));
    assert_eq!(done.unwrap().now.revision, 3);
    assert_eq!(x(&design), json!(5));
    design.undo(&USER).unwrap();
    assert_eq!(x(&design), json!(10));
}

#[test]
fn knows_what_is_selected_and_who_works_where() {
    let mac = Mac::new();
    let design = mac.create("bills.zob");
    let selection = Selection {
        page: Some(design.now().doc.pages()[0].id),
        layers: vec!["card0001".parse().unwrap()],
        view: None,
    };
    design.select(selection.clone());
    design.select(selection.clone());
    assert_eq!(design.selection(), selection);
    let claude = mac.engine.join("Claude");
    let card = vec!["card0001".parse().unwrap()];
    design.work(claude.author(), card.clone(), "Reading");
    design.work(claude.author(), card.clone(), "Adding the list");
    let workers = design.workers();
    assert_eq!(workers.len(), 1);
    assert_eq!(
        (&workers[0].on, &*workers[0].what),
        (&card, "Adding the list")
    );
    // Somebody who hasn't done anything for a while isn't at it any more.
    let at = mac.engine.now();
    assert!(workers[0].is_busy(at) && workers[0].is_busy(at + 179_000));
    assert!(!workers[0].is_busy(at + 180_000));
    design.rest(claude.author());
    design.rest(claude.author());
    assert_eq!(design.workers(), []);
    assert_eq!(
        mac.heard(),
        [
            "selected bills",
            "joined Claude",
            "working bills",
            "working bills",
            "working bills"
        ]
    );
}

#[test]
fn copies_go_to_icloud_every_ten_minutes_at_most() {
    let mac = Mac::new();
    let design = mac.create("bills.zob");
    let folder = mac.folder.path().join("iCloud/Zoba Backups/bills");
    let copies = || {
        let all = fs::read_dir(&folder).into_iter().flatten().flatten();
        all.filter(|entry| entry.path().is_file()).count()
    };
    mac.wait(2);
    assert_eq!(copies(), 1);
    update(&design, &USER, "card0001", json!({"x": 10}));
    mac.wait(500);
    assert_eq!(copies(), 1);
    mac.wait(100);
    assert_eq!(copies(), 2);
    mac.wait(1_000);
    assert_eq!(copies(), 2, "nothing had changed");
    update(&design, &USER, "card0001", json!({"x": 20}));
    mac.engine.close(&design, &USER).unwrap();
    assert_eq!(copies(), 3, "a last one when it is closed");
    // When it can't be done, it says so.
    fs::remove_dir_all(&folder).unwrap();
    fs::write(&folder, "in the way").unwrap();
    let design = mac.open("bills.zob");
    update(&design, &USER, "card0001", json!({"x": 30}));
    mac.wait(600);
    assert!(matches!(design.troubles()[..], [Trouble::NoBackup(_)]));
    fs::remove_file(&folder).unwrap();
    mac.wait(600);
    assert_eq!(design.troubles(), []);
    assert_eq!(copies(), 1);
}

#[test]
fn it_says_when_it_was_saved_and_copied() {
    let mac = Mac::new();
    let design = mac.create("bills.zob");
    let first = design.saved_at();
    assert_eq!(first, mac.clock.now());
    assert_eq!(design.backed_up_at(), None);
    mac.wait(5);
    let copied = design.backed_up_at();
    assert_eq!(copied, Some(mac.clock.now()));
    assert_eq!(design.saved_at(), first, "nothing had changed");
    update(&design, &USER, "card0001", json!({"x": 10}));
    mac.wait(5);
    assert_eq!(design.saved_at(), mac.clock.now());
    assert_eq!(design.backed_up_at(), copied, "it isn't time yet");
    // A copy is remembered, and a file says itself when it was written.
    mac.engine.close(&design, &USER).unwrap();
    let last = mac.clock.now();
    let file = fs::File::options()
        .write(true)
        .open(mac.at("bills.zob"))
        .unwrap();
    let hour = std::time::Duration::from_secs(3_600);
    file.set_modified(std::time::UNIX_EPOCH + hour).unwrap();
    let design = mac.open("bills.zob");
    assert_eq!(design.saved_at(), 3_600_000);
    assert_eq!(design.backed_up_at(), Some(last));
}

#[test]
fn whoever_listens_may_use_the_design() {
    let mac = Mac::new();
    let design = mac.create("bills.zob");
    let other = design.clone();
    let listening = mac.engine.listen(move |event| {
        if matches!(event, Event::Saved(_) | Event::Moved(_) | Event::Trouble(_)) {
            let _ = other.save();
            let _ = other.troubles();
        }
    });
    update(&design, &USER, "card0001", json!({"x": 10}));
    fs::rename(design.path(), mac.at("rent.zob")).unwrap();
    mac.wait(2);
    fs::remove_file(design.path()).unwrap();
    mac.wait(2);
    assert_eq!(design.troubles(), [], "the listener put it back");
    drop(listening);
}

#[test]
fn a_file_with_a_damaged_line_says_which() {
    let mac = Mac::new();
    let design = mac.create("bills.zob");
    mac.engine.close(&design, &USER).unwrap();
    let broken = mac.read("bills.zob") + "{\"layer\":\n";
    fs::write(mac.at("bills.zob"), &broken).unwrap();
    let design = mac.open("bills.zob");
    let notices = design.notices();
    assert!(matches!(&notices[..], [Notice::Problem(problem)] if problem.line == 5));
    add(&design, &USER, json!({"id": "new00001", "type": "rect"}));
    fs::write(design.path(), broken.replace("\"x\":5", "\"x\":6")).unwrap();
    mac.wait(2);
    assert!(matches!(design.notices()[..], [Notice::Problem(_)]));
    assert_eq!(x(&design), json!(6));
    assert!(design.is_open_for(&USER));
    assert_eq!(
        format!("{design:?}"),
        format!("Design({})", design.path().display())
    );
}
