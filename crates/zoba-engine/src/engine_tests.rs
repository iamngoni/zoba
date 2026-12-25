//
//  Zoba
//  engine_tests.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for everything that is open, and everyone who works in it.

use std::{slice, sync::Barrier, time::Instant};

use serde_json::json;
use zoba_doc::testing::path;
use zoba_file::Key;

use super::*;
use crate::testing::{Mac, USER, add, change_file, edit, get, update};

#[test]
fn a_new_design_is_a_file_at_once() {
    let mac = Mac::new();
    let design = mac
        .engine
        .create(&mac.at("new folder/bills"), Some("All bills"), &USER)
        .unwrap();
    assert_eq!(design.path(), mac.at("new folder/bills.zob"));
    assert!(design.path().is_file());
    let now = design.now();
    assert_eq!((now.revision, &**now.doc.name()), (0, "All bills"));
    assert_eq!(now.doc.id(), design.id());
    let taken = mac
        .engine
        .create(&mac.at("new folder/bills.zob"), None, &USER);
    assert!(matches!(taken, Err(EngineError::Taken(_))), "{taken:?}");
    let bad = mac
        .engine
        .create(&mac.at("new folder/bills.zob/x"), None, &USER);
    assert!(matches!(bad, Err(EngineError::Disk(..))), "{bad:?}");
}

#[test]
fn a_file_is_one_design_whatever_it_is_called() {
    let mac = Mac::new();
    let design = mac.create("bills.zob");
    let link = mac.at("link.zob");
    #[cfg(unix)]
    std::os::unix::fs::symlink(design.path(), &link).unwrap();
    #[cfg(windows)]
    std::os::windows::fs::symlink_file(design.path(), &link).unwrap();
    fs::hard_link(design.path(), mac.at("other.zob")).unwrap();
    for name in ["bills.zob", "link.zob", "../designs/bills.zob", "other.zob"] {
        assert_eq!(mac.open(name), design, "{name}");
    }
    assert_eq!(mac.engine.designs(), [design]);
}

#[test]
fn says_why_a_file_cannot_be_opened() {
    let mac = Mac::new();
    let why = |name: &str, content: &str| {
        if !content.is_empty() {
            fs::write(mac.at(name), content).unwrap();
        }
        let error = mac.engine.open(&mac.at(name), &USER).unwrap_err();
        let error = error.to_string();
        error.replace(&mac.at("").display().to_string(), "")
    };
    assert_eq!(why("none.zob", ""), "there is no file at none.zob");
    assert_eq!(
        why("list.zob", "eggs"),
        "list.zob can't be opened: this isn't a Zoba design: its first line should start with {\"zob\":1"
    );
    assert_eq!(
        why(
            "later.zob",
            "{\"zob\":2,\"id\":\"d3s1gn01\",\"name\":\"Later\"}\n"
        ),
        "later.zob was made by a newer Zoba. Update this one to open it"
    );
    assert_eq!(
        why("both.zob", "<<<<<<< HEAD\n=======\n>>>>>>> main\n"),
        "both.zob has a git conflict in it. Resolve that first"
    );
    let folder = if cfg!(windows) {
        "Access is denied"
    } else {
        "directory"
    };
    assert!(why("", "").contains(folder));
    assert_eq!(mac.engine.designs(), []);
}

#[test]
fn only_one_zoba_runs() {
    let mac = Mac::new();
    let places = mac.engine.0.places.clone();
    let clock = mac.clock.clone();
    let blocked = Places {
        data: mac.at("file/Zoba"),
        ..places.clone()
    };
    fs::write(mac.at("file"), "").unwrap();
    let failed = Engine::start(blocked, clock.clone());
    assert!(matches!(failed, Err(EngineError::Disk(..))));

    let second = Engine::start(places.clone(), clock.clone());
    assert!(matches!(second, Err(EngineError::Running)));
    assert!(format!("{:?}", mac.engine).starts_with("Engine("));
    let Mac { folder, engine, .. } = mac;
    drop(engine);
    Engine::start(places, clock).unwrap();
    drop(folder);
}

#[test]
fn agents_have_names_of_their_own() {
    let mac = Mac::new();
    let one = mac.engine.join("Claude");
    let two = mac.engine.join("Claude");
    let codex = mac.engine.join("Codex");
    let names = |engine: &Engine| -> Vec<String> {
        engine.agents().iter().map(Author::to_string).collect()
    };
    assert_eq!(names(&mac.engine), ["Claude", "Claude 2", "Codex"]);
    assert_ne!(one.author().key(), two.author().key());
    drop(one);
    assert_eq!(names(&mac.engine), ["Claude 2", "Codex"]);
    let again = mac.engine.join("Claude");
    assert_eq!(names(&mac.engine), ["Claude 2", "Codex", "Claude"]);
    drop((two, codex, again));
    assert_eq!(mac.engine.agents(), []);
    assert_eq!(
        mac.heard()[..4],
        [
            "joined Claude",
            "joined Claude 2",
            "joined Codex",
            "left Claude"
        ]
    );
    // It is known where they work, when they say so.
    let folder = Path::new("/Users/rudo/dueo");
    let own = mac.engine.join_from("Claude", Some(folder));
    assert_eq!(mac.engine.project_of(own.author()).as_deref(), Some(folder));
    let other = mac.engine.join("Codex");
    assert_eq!(mac.engine.project_of(other.author()), None);
    assert_eq!(mac.engine.project_of(&USER), None);
    drop((own, other));
    // One that outlives the engine is no trouble.
    let late = mac.engine.join("Late");
    let listening = mac.engine.listen(|_| {});
    drop(mac);
    drop((late, listening));
}

#[test]
fn opening_a_design_again_is_not_a_look_at_it() {
    let mac = Mac::new();
    let design = mac.create("bills.zob");
    let (claude, codex) = (mac.engine.join("Claude"), mac.engine.join("Codex"));
    let open = |who: &Author| mac.engine.open(&design.path(), who).unwrap();
    open(claude.author());
    open(codex.author());
    update(&design, codex.author(), "card0001", json!({"x": 10}));
    // Every tool an agent uses opens the design, and that shouldn't hide what
    // others did.
    open(claude.author());
    let news = design.look(claude.author()).unwrap();
    assert_eq!(news.changes.len(), 1);
    assert!(design.look(claude.author()).is_none());
    // After it was closed there is nothing to compare with.
    update(&design, codex.author(), "card0001", json!({"x": 20}));
    mac.engine.close(&design, claude.author()).unwrap();
    open(claude.author());
    assert!(design.look(claude.author()).is_none());
}

#[test]
fn a_design_stays_open_until_the_last_one_leaves() {
    let mac = Mac::new();
    let design = mac.create("bills.zob");
    let claude = mac.engine.join("Claude");
    let same = mac.engine.open(&design.path(), claude.author()).unwrap();
    assert_eq!(same, design);
    assert!(design.is_open_for(claude.author()));
    update(&design, claude.author(), "card0001", json!({"x": 10}));
    design.work(claude.author(), Vec::new(), "Moving it");
    mac.engine.set_front(Some(&design));
    mac.engine.close(&design, &USER).unwrap();
    assert_eq!(mac.engine.designs(), slice::from_ref(&design));
    assert!(!design.is_saved());
    mac.heard();
    drop(claude);
    assert!(design.is_saved());
    assert_eq!(design.workers(), []);
    assert_eq!(mac.engine.designs(), []);
    assert_eq!(mac.engine.front(), None);
    assert_eq!(
        mac.heard(),
        [
            "working bills",
            "saved bills",
            "closed bills",
            "left Claude"
        ]
    );
}

#[test]
fn a_design_that_cannot_be_saved_stays_open_unless_it_is_abandoned() {
    let mac = Mac::new();
    let design = mac.create("bills.zob");
    let folder = design.path();
    let aside = mac.at("aside");
    fs::rename(&folder, &aside).unwrap();
    fs::remove_file(&aside).unwrap();
    update(&design, &USER, "card0001", json!({"x": 10}));
    assert_eq!(mac.engine.close(&design, &USER), Err(Trouble::Gone));
    assert_eq!(mac.engine.designs(), slice::from_ref(&design));
    mac.engine.abandon(&design, &USER);
    assert_eq!(mac.engine.designs(), []);
}

#[test]
fn what_was_not_saved_comes_back_after_a_crash() {
    let mac = Mac::new();
    let design = mac.create("bills.zob");
    update(&design, &USER, "card0001", json!({"x": 10}));
    drop(design);
    let mac = mac.crash();
    let design = mac.open("bills.zob");
    assert_eq!(design.notices(), [Notice::Recovered(1)]);
    assert_eq!(get(&design.now().doc, "card0001", Key::X), json!(10));
    mac.wait(2);
    assert!(mac.read("bills.zob").contains("\"x\":10"));
}

#[test]
fn shutting_down_saves_everything() {
    let mac = Mac::new();
    let (bills, rent) = (mac.create("bills.zob"), mac.create("rent.zob"));
    let gone = mac.create("gone.zob");
    for design in [&bills, &rent, &gone] {
        update(design, &USER, "card0001", json!({"x": 10}));
    }
    fs::remove_file(gone.path()).unwrap();
    mac.engine.set_front(Some(&bills));
    let left = mac.engine.shut_down();
    assert_eq!(left, [(mac.at("gone.zob"), Trouble::Gone)]);
    assert_eq!(mac.engine.designs(), []);
    assert_eq!(mac.engine.front(), None);
    assert_eq!(mac.engine.tend(), None);
    for name in ["bills.zob", "rent.zob"] {
        assert!(mac.read(name).contains("\"x\":10"));
    }
    let names: Vec<String> = mac
        .engine
        .recent()
        .iter()
        .map(|known| known.name.to_string())
        .collect();
    assert_eq!(names.len(), 2);
}

/// A library with a button, and a design that uses it.
fn with_kit(mac: &Mac) -> (Design, Design) {
    let kit = mac.create("kit.zob");
    add(
        &kit,
        &USER,
        json!({"id": "butt0n01", "type": "frame", "name": "Button", "component": true, "fill": "#0000FF"}),
    );
    kit.save().unwrap();
    let bills = mac.create("bills.zob");
    edit(&bills, &USER, |draft| {
        draft.add_library("kit", "kit.zob").map(drop)
    })
    .unwrap();
    add(
        &bills,
        &USER,
        json!({"id": "use00001", "type": "use", "of": "kit:butt0n01"}),
    );
    (kit, bills)
}

/// How the button looks from another design.
fn button(design: &Design) -> Option<serde_json::Value> {
    let doc = design.now().doc;
    let found = doc.component(&"kit:butt0n01".parse().unwrap())?;
    Some(get(found.doc, "butt0n01", Key::Fill))
}

#[test]
fn a_library_is_always_as_it_is_now() {
    let mac = Mac::new();
    let (kit, bills) = with_kit(&mac);
    assert_eq!(button(&bills), Some(json!("#0000FF")));
    mac.heard();
    update(&kit, &USER, "butt0n01", json!({"fill": "#00FF00"}));
    assert_eq!(button(&bills), Some(json!("#00FF00")));
    assert_eq!(mac.heard(), ["kit is 3 by the user", "linked bills"]);
    // It stays linked while the design itself changes.
    update(&bills, &USER, "card0001", json!({"x": 10}));
    assert_eq!(button(&bills), Some(json!("#00FF00")));
    // Closing the library leaves it there for the design.
    mac.engine.close(&kit, &USER).unwrap();
    assert_eq!(mac.engine.designs(), slice::from_ref(&bills));
    change_file(&kit.path(), "#00FF00", "#FF00FF");
    mac.wait(2);
    assert_eq!(button(&bills), Some(json!("#FF00FF")));
    // And it goes with the design.
    mac.heard();
    mac.engine.close(&bills, &USER).unwrap();
    assert!(mac.heard().contains(&"closed kit".to_owned()));
    let bills = mac.open("bills.zob");
    assert_eq!(button(&bills), Some(json!("#FF00FF")));
    assert_eq!(mac.engine.designs(), [bills]);
}

#[test]
fn a_library_that_is_missing_is_looked_for() {
    let mac = Mac::new();
    let (kit, bills) = with_kit(&mac);
    let _ = mac.engine.shut_down();
    let aside = mac.at("aside");
    fs::rename(kit.path(), &aside).unwrap();
    let bills = {
        drop(bills);
        mac.open("bills.zob")
    };
    assert_eq!(button(&bills), None);
    let troubles = bills.troubles();
    assert!(matches!(&troubles[..], [Trouble::Library(name, _)] if &**name == "kit"));
    assert!(
        troubles[0]
            .to_string()
            .starts_with("its library `kit` can't be used: there is no file at")
    );
    fs::rename(&aside, kit.path()).unwrap();
    mac.wait(20);
    assert_eq!(button(&bills), Some(json!("#0000FF")));
    assert_eq!(bills.troubles(), []);
}

#[test]
fn a_library_that_is_not_used_any_more_is_closed() {
    let mac = Mac::new();
    let (kit, bills) = with_kit(&mac);
    mac.engine.close(&kit, &USER).unwrap();
    mac.heard();
    edit(&bills, &USER, |draft| {
        draft.remove_library("kit", zoba_doc::Users::Remove)
    })
    .unwrap();
    assert_eq!(button(&bills), None);
    assert!(mac.heard().contains(&"closed kit".to_owned()));
    // Taking that back opens it again.
    bills.undo(&USER).unwrap();
    assert_eq!(button(&bills), Some(json!("#0000FF")));
}

#[test]
fn libraries_can_use_each_other() {
    let mac = Mac::new();
    let (kit, bills) = with_kit(&mac);
    edit(&kit, &USER, |draft| {
        draft.add_library("bills", "bills.zob").map(drop)
    })
    .unwrap();
    edit(&kit, &USER, |draft| {
        draft.add_library("me", "kit.zob").map(drop)
    })
    .unwrap();
    update(&kit, &USER, "butt0n01", json!({"fill": "#00FF00"}));
    assert_eq!(button(&bills), Some(json!("#00FF00")));
    let doc = kit.now().doc;
    assert_eq!(doc.linked().len(), 1, "it isn't its own library");
    assert!(
        doc.linked()["bills"].linked().is_empty(),
        "it ends somewhere"
    );
    mac.engine.close(&kit, &USER).unwrap();
    assert_eq!(mac.engine.designs(), slice::from_ref(&bills));
    mac.engine.close(&bills, &USER).unwrap();
    assert!(mac.engine.0.designs().is_empty());
}

#[test]
fn eight_agents_in_eight_designs_do_not_wait_for_each_other() {
    let mac = Mac::new();
    let start = Barrier::new(8);
    thread::scope(|scope| {
        for number in 0..8 {
            let (mac, start) = (&mac, &start);
            scope.spawn(move || {
                let agent = mac.engine.join("Claude");
                let at = mac.at(&format!("{number}.zob"));
                let design = mac.engine.create(&at, None, agent.author()).unwrap();
                start.wait();
                for layer in 0..50 {
                    let id = format!("l{layer:07}");
                    add(
                        &design,
                        agent.author(),
                        json!({"id": id, "type": "rect", "x": layer}),
                    );
                }
            });
        }
    });
    // Everyone has left, so everything is saved.
    assert_eq!(mac.engine.designs(), []);
    for number in 0..8 {
        let design = mac.open(&format!("{number}.zob"));
        assert_eq!(design.now().doc.layer_count(), 50);
    }
}

#[test]
fn three_agents_and_the_user_in_one_design_lose_nothing() {
    let mac = Mac::new();
    let design = mac.create("bills.zob");
    let start = Barrier::new(4);
    let agents: Vec<Session> = ["Claude", "Claude", "Codex"]
        .map(|name| mac.engine.join(name))
        .into_iter()
        .collect();
    let everyone: Vec<Author> = agents
        .iter()
        .map(|agent| agent.author().clone())
        .chain([USER])
        .collect();
    thread::scope(|scope| {
        for (number, who) in everyone.iter().enumerate() {
            let (design, start) = (&design, &start);
            scope.spawn(move || {
                design.look(who);
                let frame = format!("fr{number:06}");
                add(design, who, json!({"id": frame, "type": "frame"}));
                start.wait();
                for layer in 0..60 {
                    let id = format!("l{number}{layer:06}");
                    let into = json!({"id": id, "type": "rect"});
                    let insert = |draft: &mut zoba_doc::Draft| {
                        draft.insert_json(&path(&frame), zoba_doc::At::End, &into)?;
                        // Everyone also writes in the one place they share.
                        draft.update(
                            &path("card0001"),
                            &zoba_doc::testing::map(&json!({"gap": layer})),
                        )
                    };
                    // An agent that would undo what others did looks, and
                    // tries again.
                    while edit(design, who, insert).is_err() {}
                }
            });
        }
        let engine = &mac.engine;
        let clock = &mac.clock;
        scope.spawn(move || {
            for _ in 0..40 {
                clock.advance(1_000);
                engine.tend();
                thread::sleep(Duration::from_millis(2));
            }
        });
    });
    let doc = design.now().doc;
    assert_eq!(doc.check(), Ok(()));
    for number in 0..4 {
        let children = doc.children(&path(&format!("fr{number:06}")));
        assert_eq!(children.len(), 60, "{number}");
    }
    // Everyone can take back everything they did, and nothing else.
    for who in &everyone[..3] {
        while design.undo(who).is_some() {}
    }
    let doc = design.now().doc;
    assert_eq!(doc.children(&path("fr000003")).len(), 60);
    assert!(doc.layer("fr000000".parse().unwrap()).is_none());
    design.save().unwrap();
    drop(design);
    let mac = mac.crash();
    assert_eq!(mac.open("bills.zob").now().doc, doc);
}

#[test]
fn everything_happens_by_itself_on_a_real_clock() {
    let folder = tempfile::tempdir().unwrap();
    let places = Places::in_home(folder.path());
    let engine = Engine::start(places, Clock::default()).unwrap();
    let at = folder.path().join("bills.zob");
    let design = engine.create(&at, None, &USER).unwrap();
    add(
        &design,
        &USER,
        json!({"id": "card0001", "type": "rect", "x": 5}),
    );
    let until = |what: &str, done: &dyn Fn() -> bool| {
        let start = Instant::now();
        while !done() {
            assert!(start.elapsed() < Duration::from_secs(30), "{what}");
            thread::sleep(Duration::from_millis(20));
        }
    };
    until("saves", &|| design.is_saved());
    change_file(&at, "\"x\":5", "\"x\":6");
    until("sees what another program wrote", &|| {
        get(&design.now().doc, "card0001", Key::X) == json!(6)
    });
    drop(design);
    drop(engine);
}
