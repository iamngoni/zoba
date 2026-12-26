//
//  Zoba
//  files_tests.rs
//
//  Created by Ngonidzashe Mangudya on 26/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for what is done with a design's file.

use std::{collections::HashSet, fs, slice};

use proptest::prelude::*;
use serde_json::json;
use zoba_doc::testing::{map, path};
use zoba_file::{Asset, Key, testing::config};

use super::*;
use crate::{
    Notice,
    testing::{Mac, USER, add, close, edit, get, update},
};

/// What the design in a file is called.
fn called(mac: &Mac, name: &str) -> String {
    let file = zoba_file::read(&mac.read(name)).unwrap().file;
    file.header.name.to_string()
}

/// The recent designs: the file, what the design is called, and when it was
/// opened, in seconds since the first one was.
fn recent(mac: &Mac) -> Vec<(String, String, i64)> {
    let all = mac.engine.recent().into_iter();
    all.map(|own| {
        let file = own.path.file_name().unwrap().to_string_lossy().into_owned();
        let since = own.opened / 1000 - crate::testing::NOON;
        (file, own.name.to_string(), since)
    })
    .collect()
}

/// The names of the files beside the designs.
fn files(mac: &Mac) -> Vec<String> {
    let all = fs::read_dir(mac.at("")).unwrap().flatten();
    let mut names: Vec<_> = all
        .map(|own| own.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

/// A design that somebody has closed again.
fn closed(mac: &Mac, name: &str) -> PathBuf {
    let design = mac.create(name);
    let path = design.path();
    mac.engine.close(&design, &USER).unwrap();
    mac.wait(60);
    mac.heard();
    path
}

#[test]
fn a_design_gets_another_name() {
    let mac = Mac::new();
    let path = closed(&mac, "Untitled 4.zob");
    closed(&mac, "Rent.zob");
    let to = mac.engine.rename(&path, "Highseat").unwrap();
    assert_eq!(to, mac.at("Highseat.zob"));
    assert_eq!(files(&mac), ["Highseat.zob", "Rent.zob"]);
    // It was called what its file was, so agents know it by its new name too.
    assert_eq!(called(&mac, "Highseat.zob"), "Highseat");
    // Nobody has opened it, and it stays where it was among the others.
    assert_eq!(
        recent(&mac),
        [
            ("Rent.zob".into(), "Rent".into(), 60),
            ("Highseat.zob".into(), "Highseat".into(), 0)
        ]
    );
    assert_eq!(mac.engine.designs(), []);
    let heard = mac.heard();
    assert!(heard.contains(&"moved Highseat".to_owned()), "{heard:?}");
    assert!(
        !heard.iter().any(|own| own.starts_with("opened")),
        "{heard:?}"
    );
    // Its history has come along.
    let design = mac.open("Highseat.zob");
    assert!(design.history(None, 10).len() > 1);
    assert_eq!(design.notices(), []);
}

#[test]
fn a_design_with_a_name_of_its_own_keeps_it() {
    let mac = Mac::new();
    let path = closed(&mac, "bills.zob");
    let design = mac.open("bills.zob");
    edit(&design, &USER, |draft| {
        draft.rename("All our bills");
        Ok(())
    })
    .unwrap();
    mac.engine.close(&design, &USER).unwrap();
    mac.engine.rename(&path, "money").unwrap();
    assert_eq!(called(&mac, "money.zob"), "All our bills");
    assert_eq!(recent(&mac)[0].1, "All our bills");
}

#[test]
fn whoever_has_it_open_still_has() {
    let mac = Mac::new();
    let design = mac.create("bills.zob");
    let claude = mac.engine.join("Claude");
    mac.engine.open(&design.path(), claude.author()).unwrap();
    update(&design, claude.author(), "card0001", json!({"x": 10}));
    mac.heard();
    let to = mac.engine.rename(&design.path(), "rent").unwrap();
    assert_eq!(design.path(), to);
    assert_eq!(mac.engine.designs(), slice::from_ref(&design));
    assert!(design.is_open_for(&USER) && design.is_open_for(claude.author()));
    assert!(!mac.heard().iter().any(|own| own.starts_with("closed")));
    assert_eq!(&**design.now().doc.name(), "rent");
    let steps = design.history(None, 3);
    assert!(
        steps
            .iter()
            .flat_map(|own| &own.note)
            .any(|own| &*own.what == "Renamed the file"),
        "{steps:?}"
    );
    mac.wait(3);
    assert!(design.is_saved());
    assert_eq!(called(&mac, "rent.zob"), "rent");
    assert!(mac.read("rent.zob").contains("\"x\":10"));
    assert_eq!(design.troubles(), []);
}

#[test]
fn another_file_never_goes() {
    let mac = Mac::new();
    let path = closed(&mac, "bills.zob");
    closed(&mac, "rent.zob");
    let before = (mac.read("bills.zob"), mac.read("rent.zob"));
    let taken = mac.engine.rename(&path, "rent").unwrap_err();
    assert!(
        matches!(&taken, EngineError::Taken(own) if *own == mac.at("rent.zob")),
        "{taken}"
    );
    assert_eq!((mac.read("bills.zob"), mac.read("rent.zob")), before);
    assert_eq!(mac.engine.recent().len(), 2);
    assert!(mac.engine.0.designs().is_empty());
}

#[test]
fn only_its_capitals_can_change() {
    let mac = Mac::new();
    let path = closed(&mac, "bills.zob");
    let to = mac.engine.rename(&path, "Bills").unwrap();
    assert_eq!(to, mac.at("Bills.zob"));
    assert_eq!(files(&mac), ["Bills.zob"]);
    assert_eq!(called(&mac, "Bills.zob"), "Bills");
    // The same name again is no work at all.
    mac.heard();
    assert_eq!(mac.engine.rename(&to, "Bills.zob").unwrap(), to);
    assert_eq!(mac.heard(), [""; 0]);
}

#[test]
fn a_name_is_made_to_fit() {
    let long = "é".repeat(150);
    for (typed, name) in [
        ("  Home / dark ", Some("Home - dark")),
        ("Home.zob", Some("Home")),
        ("Home.ZOB", Some("Home")),
        ("Home .zob", Some("Home")),
        ("v1.2", Some("v1.2")),
        ("é.zo", Some("é.zo")),
        ("zob", Some("zob")),
        (".zob", Some("zob")),
        (" . ", None),
        ("", None),
    ] {
        assert_eq!(titled(typed).as_deref(), name, "{typed:?}");
    }
    assert_eq!(titled(&long).unwrap(), "é".repeat(100));
    let mac = Mac::new();
    let path = closed(&mac, "bills.zob");
    let error = mac.engine.rename(&path, "...").unwrap_err();
    assert_eq!(error.to_string(), "a file can't be called `...`");
    let gone = mac.engine.rename(&mac.at("gone.zob"), "one").unwrap_err();
    assert!(matches!(gone, EngineError::Missing(_)), "{gone}");
    // An ending that isn't Zoba's own is mended on the way.
    assert_eq!(beside(&mac.at("bills.ZOB"), "rent"), mac.at("rent.ZOB"));
    assert_eq!(beside(&mac.at("bills"), "rent"), mac.at("rent.zob"));
    assert_eq!(beside(&mac.at("v1.2"), "rent"), mac.at("rent.zob"));
}

#[test]
fn says_why_a_name_cannot_change() {
    let mac = Mac::new();
    let path = closed(&mac, "bills.zob");
    close(&mac.at(""), true);
    let error = mac.engine.rename(&path, "rent");
    close(&mac.at(""), false);
    let error = error.unwrap_err();
    assert!(
        matches!(&error, EngineError::Disk(own, _) if *own == path),
        "{error}"
    );
    assert_eq!(files(&mac), ["bills.zob"]);
    assert!(mac.engine.0.designs().is_empty());
    // A file nobody can write is left alone, with what isn't in it yet.
    let design = mac.open("bills.zob");
    update(&design, &USER, "card0001", json!({"x": 10}));
    let mut rights = fs::metadata(&path).unwrap().permissions();
    rights.set_readonly(true);
    fs::set_permissions(&path, rights.clone()).unwrap();
    let error = mac.engine.rename(&path, "rent").unwrap_err();
    assert!(
        matches!(&error, EngineError::Unsaved(own, _) if *own == path),
        "{error}"
    );
    assert_eq!(files(&mac), ["bills.zob"]);
    #[expect(
        clippy::permissions_set_readonly_false,
        reason = "only the test has it"
    )]
    rights.set_readonly(false);
    fs::set_permissions(&path, rights).unwrap();
}

#[test]
fn a_copy_is_a_design_of_its_own() {
    let mac = Mac::new();
    let design = mac.create("Home.zob");
    // What isn't saved yet is in it too.
    update(&design, &USER, "card0001", json!({"x": 77}));
    mac.wait(1);
    mac.heard();
    let copy = mac.engine.duplicate(&design.path()).unwrap();
    assert_eq!(copy, mac.at("Home copy.zob"));
    assert_eq!(called(&mac, "Home copy.zob"), "Home copy");
    assert!(!mac.heard().iter().any(|own| own.starts_with("opened")));
    assert_eq!(mac.engine.designs(), slice::from_ref(&design));
    assert_eq!(
        &recent(&mac)[0],
        &("Home copy.zob".into(), "Home copy".into(), 1)
    );
    let own = mac.engine.open(&copy, &USER).unwrap();
    assert_ne!(own.id(), design.id());
    assert_eq!(get(&own.now().doc, "card0001", Key::X), json!(77));
    assert_eq!(own.now().doc.pages(), design.now().doc.pages());
    // It starts without a past.
    assert_eq!(own.now().revision, 0);
    update(&own, &USER, "card0001", json!({"x": 1}));
    assert_eq!(get(&design.now().doc, "card0001", Key::X), json!(77));
    // The next ones are numbered, and so are copies of a copy.
    let names = [&design.path(), &design.path(), &copy].map(|path| {
        let copy = mac.engine.duplicate(path).unwrap();
        copy.file_name().unwrap().to_string_lossy().into_owned()
    });
    assert_eq!(
        names,
        ["Home copy 2.zob", "Home copy 3.zob", "Home copy 4.zob"]
    );
}

#[test]
fn a_copy_only_has_the_pictures_it_shows() {
    let mac = Mac::new();
    let design = mac.create("bills.zob");
    let pictures =
        ["one", "two"].map(|name| Asset::picture(name, "image/png", (1, 1), name.as_bytes()));
    edit(&design, &USER, |draft| {
        let [shown, _] = pictures.clone().map(|own| draft.add_asset(own));
        let fill = json!({"paint": "image", "asset": shown.as_str()});
        draft.update(&path("card0001"), &map(&json!({"fill": fill})))
    })
    .unwrap();
    assert_eq!(design.now().doc.assets().count(), 2);
    let copy = mac.engine.duplicate(&design.path()).unwrap();
    let copy = zoba_file::read(&fs::read_to_string(copy).unwrap()).unwrap();
    assert_eq!(copy.file.assets.len(), 1);
}

#[test]
fn a_design_of_another_name_is_copied_with_it() {
    let mac = Mac::new();
    let path = mac.at("bills.zob");
    let design = mac.engine.create(&path, Some("Money"), &USER).unwrap();
    mac.engine.close(&design, &USER).unwrap();
    mac.engine.duplicate(&path).unwrap();
    assert_eq!(called(&mac, "bills copy.zob"), "Money");
    let gone = mac.engine.duplicate(&mac.at("gone.zob")).unwrap_err();
    assert!(matches!(gone, EngineError::Missing(_)), "{gone}");
    close(&mac.at(""), true);
    let error = mac.engine.duplicate(&path);
    close(&mac.at(""), false);
    assert!(matches!(error, Err(EngineError::Disk(..))), "{error:?}");
    assert_eq!(files(&mac), ["bills copy.zob", "bills.zob"]);
}

#[test]
fn a_design_is_left_out_until_it_is_opened_again() {
    let mac = Mac::new();
    let path = closed(&mac, "bills.zob");
    closed(&mac, "rent.zob");
    let names = |mac: &Mac| -> Vec<String> { recent(mac).into_iter().map(|own| own.0).collect() };
    mac.engine.leave_out(&path).unwrap();
    assert_eq!(names(&mac), ["rent.zob"]);
    assert!(path.is_file());
    // It is where it was when somebody thinks better of it.
    mac.engine.take_back_in(&path).unwrap();
    assert_eq!(names(&mac), ["rent.zob", "bills.zob"]);
    mac.engine.leave_out(&path).unwrap();
    // It doesn't come back by itself, whatever becomes of it.
    let to = mac.engine.rename(&path, "money").unwrap();
    let mac = mac.crash();
    assert_eq!(names(&mac), ["rent.zob"]);
    mac.engine.open(&to, &USER).unwrap();
    assert_eq!(names(&mac), ["money.zob", "rent.zob"]);
    // One nobody knows can't be left out, and that is no trouble.
    mac.engine.leave_out(&mac.at("gone.zob")).unwrap();
}

#[test]
fn a_library_is_not_opened_with_the_design_that_uses_it() {
    let mac = Mac::new();
    let (kit, path) = (closed(&mac, "kit.zob"), closed(&mac, "bills.zob"));
    let design = mac.open("bills.zob");
    edit(&design, &USER, |draft| {
        draft.add_library("kit", "kit.zob").map(drop)
    })
    .unwrap();
    mac.engine.close(&design, &USER).unwrap();
    mac.wait(60);
    mac.engine.leave_out(&kit).unwrap();
    mac.heard();
    let design = mac.open("bills.zob");
    // Whoever shows what is opened shows what somebody wanted.
    assert_eq!(mac.heard(), ["linked bills", "opened bills"]);
    assert_eq!(recent(&mac), [("bills.zob".into(), "bills".into(), 180)]);
    // And when somebody does want the library, it is told.
    mac.open("kit.zob");
    assert_eq!(mac.heard(), ["opened kit"]);
    assert_eq!(mac.engine.recent().len(), 2);
    // In another folder it would have to be found again.
    mac.engine.close(&design, &USER).unwrap();
    mac.engine.rename(&path, "rent").unwrap();
    assert_eq!(mac.open("rent.zob").troubles(), []);
}

#[test]
fn a_design_is_thrown_away_and_comes_back() {
    let mac = Mac::new();
    let path = closed(&mac, "bills.zob");
    let before = (mac.read("bills.zob"), recent(&mac));
    let thrown = mac.engine.throw_away(&path).unwrap();
    assert_eq!(thrown.path, path);
    assert_eq!(files(&mac), [""; 0]);
    assert_eq!(recent(&mac), []);
    let gone = mac.engine.open(&path, &USER).unwrap_err();
    assert!(matches!(gone, EngineError::Missing(_)), "{gone}");
    mac.engine.put_back(&thrown).unwrap();
    assert_eq!((mac.read("bills.zob"), recent(&mac)), before);
    assert!(mac.open("bills.zob").history(None, 10).len() > 1);
    // It isn't in the Trash any more.
    let twice = mac.engine.put_back(&thrown).unwrap_err();
    assert!(
        matches!(&twice, EngineError::Missing(own) if *own == path),
        "{twice}"
    );
}

#[test]
fn what_is_thrown_away_is_closed_for_everybody() {
    let mac = Mac::new();
    let design = mac.create("bills.zob");
    let path = design.path();
    let claude = mac.engine.join("Claude");
    mac.engine.open(&path, claude.author()).unwrap();
    mac.engine.set_front(Some(&design));
    update(&design, claude.author(), "card0001", json!({"x": 10}));
    mac.heard();
    let thrown = mac.engine.throw_away(&path).unwrap();
    assert_eq!(
        mac.heard(),
        ["saved bills", "trouble bills", "closed bills"]
    );
    assert_eq!(mac.engine.designs(), []);
    assert_eq!(mac.engine.front(), None);
    // An agent that was in the middle of something doesn't bring it back.
    update(&design, claude.author(), "card0001", json!({"x": 20}));
    mac.wait(60);
    assert_eq!(files(&mac), [""; 0]);
    let again = mac.engine.open(&path, claude.author()).unwrap_err();
    assert!(
        again.to_string().starts_with("there is no file at"),
        "{again}"
    );
    // But what it did isn't lost when the design comes back.
    mac.engine.put_back(&thrown).unwrap();
    assert!(mac.read("bills.zob").contains("\"x\":10"));
    drop(design);
    let design = mac.open("bills.zob");
    assert_eq!(design.notices(), [Notice::Recovered(1)]);
    assert_eq!(get(&design.now().doc, "card0001", Key::X), json!(20));
}

#[test]
fn a_library_that_is_thrown_away_is_missing_the_next_time() {
    let mac = Mac::new();
    let kit = closed(&mac, "kit.zob");
    let design = mac.create("bills.zob");
    edit(&design, &USER, |draft| {
        draft.add_library("kit", "kit.zob").map(drop)
    })
    .unwrap();
    let thrown = mac.engine.throw_away(&kit).unwrap();
    // Nobody loses anything in the middle of their work.
    assert_eq!(design.troubles(), []);
    mac.wait(20);
    assert_eq!(files(&mac), ["bills.zob"]);
    mac.engine.close(&design, &USER).unwrap();
    let design = mac.open("bills.zob");
    assert_eq!(design.troubles().len(), 1);
    mac.engine.put_back(&thrown).unwrap();
    mac.wait(20);
    assert_eq!(design.troubles(), []);
}

#[test]
fn says_why_something_cannot_go_or_come_back() {
    let mac = Mac::new();
    let path = closed(&mac, "deep/bills.zob");
    let gone = mac.engine.throw_away(&mac.at("gone.zob")).unwrap_err();
    assert!(matches!(gone, EngineError::Missing(_)), "{gone}");
    // It stays when it can't be taken from its folder.
    close(&mac.at("deep"), true);
    let error = mac.engine.throw_away(&path);
    close(&mac.at("deep"), false);
    let error = error.unwrap_err();
    assert!(
        matches!(&error, EngineError::Disk(own, _) if *own == path),
        "{error}"
    );
    assert!(path.is_file());
    assert_eq!(mac.engine.recent().len(), 1);
    // Its folder is made again when that is gone too.
    let thrown = mac.engine.throw_away(&path).unwrap();
    fs::remove_dir_all(mac.at("deep")).unwrap();
    mac.engine.put_back(&thrown).unwrap();
    assert!(path.is_file());
    // Another that has its place by now stays.
    let thrown = mac.engine.throw_away(&path).unwrap();
    fs::write(&path, "another").unwrap();
    let taken = mac.engine.put_back(&thrown).unwrap_err();
    assert!(
        matches!(&taken, EngineError::Taken(own) if *own == path),
        "{taken}"
    );
    assert_eq!(mac.read("deep/bills.zob"), "another");
    // And what isn't in the Trash any more can't come back.
    fs::remove_file(&path).unwrap();
    let crate::Trash::Folder(trash) = &mac.engine.places().trash else {
        panic!("a test never uses the real one");
    };
    fs::remove_dir_all(trash).unwrap();
    let missing = mac.engine.put_back(&thrown).unwrap_err();
    assert!(
        matches!(&missing, EngineError::Missing(own) if *own == path),
        "{missing}"
    );
}

#[test]
fn many_can_ask_at_once() {
    let mac = Mac::new();
    let path = closed(&mac, "bills.zob");
    std::thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| mac.engine.duplicate(&path).unwrap());
        }
        let claude = mac.engine.join("Claude");
        for number in 0..10 {
            let design = mac.engine.open(&path, claude.author()).unwrap();
            add(
                &design,
                claude.author(),
                json!({"id": format!("n{number:07}"), "type": "rect"}),
            );
            mac.engine.close(&design, claude.author()).unwrap();
        }
    });
    let mut names = files(&mac);
    assert_eq!(names.len(), 5);
    names.retain(|name| name.contains("copy"));
    let ids: HashSet<_> = names
        .iter()
        .map(|name| zoba_file::read(&mac.read(name)).unwrap().file.header.id)
        .collect();
    assert_eq!(ids.len(), 4);
    assert_eq!(mac.open("bills.zob").now().doc.layer_count(), 12);
}

proptest! {
    #![proptest_config(config(256))]

    #[test]
    fn whatever_is_typed_is_a_name_in_the_same_folder(typed in any::<String>()) {
        if let Some(title) = titled(&typed) {
            let to = beside(Path::new("/designs/one.zob"), &title);
            prop_assert_eq!(to.parent(), Some(Path::new("/designs")));
            prop_assert_eq!(title_of(&to), title.as_str());
            prop_assert!(to.file_name().unwrap().len() <= LONGEST + 4);
            // Whoever is shown a name can type it again.
            prop_assert_eq!(titled(&title), Some(title.clone()));
        }
    }

    #[test]
    fn copies_never_repeat_themselves(title in "[a-z]{1,8}( copy( [0-9]{1,3})?)?", many in 1_usize..20) {
        let names: Vec<String> = copies(&title).take(many).collect();
        let different: HashSet<&String> = names.iter().collect();
        prop_assert_eq!(different.len(), many);
        prop_assert!(!names.contains(&title));
        // A copy of a copy goes on with the same numbers.
        let after: Vec<String> = copies(&names[0]).take(many).collect();
        prop_assert_eq!(&names[1..], &after[..many - 1]);
    }
}
