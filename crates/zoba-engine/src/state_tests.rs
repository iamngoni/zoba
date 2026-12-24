//
//  Zoba
//  state_tests.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for working on an open design, alone and with others.

use std::fs;

use proptest::prelude::*;
use serde_json::{Value as Json, json};
use tempfile::{TempDir, tempdir};
use zoba_doc::{
    At, Draft, Users,
    testing::{PAGE, design, edits, id, map, path, play},
};
use zoba_file::{Asset, Key};

use super::*;
use crate::shelf::digest;

const NOW: i64 = 1_798_026_000_000;

fn agent(name: &str) -> Author {
    Author::Agent {
        name: name.into(),
        session: format!("session of {name}").into(),
    }
}

/// A design in a folder, with a file that is only a text here.
struct Bench {
    folder: TempDir,
    state: State,
    file: String,
    now: i64,
}

fn as_file(doc: &Document) -> String {
    zoba_file::write(&doc.to_file(|_| true))
}

fn from_file(text: &str) -> Document {
    Document::from_file(zoba_file::read(text).unwrap().file)
}

impl Bench {
    fn new(doc: &Document) -> Self {
        let folder = tempdir().unwrap();
        let file = as_file(doc);
        let (state, notices) = State::open(
            folder.path(),
            from_file(&file),
            digest(file.as_bytes()).into(),
            NOW,
        );
        assert_eq!(notices, []);
        Self {
            folder,
            state,
            file,
            now: NOW,
        }
    }

    fn doc(&self) -> &Document {
        &self.state.now().doc
    }

    /// Makes an edit the way everyone does.
    fn try_edit(
        &mut self,
        by: &Author,
        what: &str,
        edit: impl FnOnce(&mut Draft),
    ) -> Result<Done, Stopped> {
        let from = self.state.now().clone();
        self.try_edit_from(from, by, what, edit)
    }

    fn try_edit_from(
        &mut self,
        from: Moment,
        by: &Author,
        what: &str,
        edit: impl FnOnce(&mut Draft),
    ) -> Result<Done, Stopped> {
        let mut draft = Draft::new(&from.doc);
        edit(&mut draft);
        let edit = Edit {
            from,
            doc: draft.finish().0,
            what: what.into(),
            group: None,
            part_of: None,
        };
        self.now += 1_000;
        self.state.commit(by, &edit, self.now)
    }

    /// Changes a layer as a part of what was done in an earlier version.
    fn update_late(&mut self, by: &Author, part_of: u64, layer: &str, keys: &Json) -> Done {
        let from = self.state.now().clone();
        let mut draft = Draft::new(&from.doc);
        draft.update(&path(layer), &map(keys)).unwrap();
        let edit = Edit {
            from,
            doc: draft.finish().0,
            what: "Put in the picture".into(),
            group: None,
            part_of: Some(part_of),
        };
        self.now += 1_000;
        self.state.commit(by, &edit, self.now).unwrap()
    }

    fn update(&mut self, by: &Author, layer: &str, keys: &Json) -> Result<Done, Stopped> {
        let what = format!("Changed {layer}");
        self.try_edit(by, &what, |draft| {
            draft.update(&path(layer), &map(keys)).unwrap();
        })
    }

    fn undo(&mut self, by: &Author) -> Option<Undone> {
        self.state.undo(by, self.now)
    }

    fn redo(&mut self, by: &Author) -> Option<Undone> {
        self.state.redo(by, self.now)
    }

    fn get(&self, layer: &str, key: Key) -> Json {
        let layer = self.doc().layer(id(layer)).expect("a layer");
        layer.to_json().remove(&key.to_string()).unwrap_or_default()
    }

    fn version(&self, revision: u64) -> Result<Document, crate::Lost> {
        if revision == self.state.now().revision {
            return Ok(self.doc().clone());
        }
        Past::of(self.folder.path()).unwrap().version(revision)
    }

    /// Says that the file is about to be written, as saving does. Gives what
    /// it would hold.
    fn start_saving(&mut self) -> String {
        let Moment { revision, doc } = self.state.now().clone();
        let file = as_file(&doc);
        let mark = Mark {
            revision,
            hash: digest(file.as_bytes()).into(),
        };
        self.state.saving(mark, self.now);
        file
    }

    fn save(&mut self) {
        self.write_bases();
        self.file = self.start_saving();
        let Moment { revision, doc } = self.state.now().clone();
        let hash = digest(self.file.as_bytes()).into();
        self.state.given(doc, hash, revision, self.now);
    }

    /// What is done in the background.
    fn write_bases(&mut self) {
        for base in self.state.recorder.bases() {
            base.write().unwrap();
        }
    }

    /// Stops Zoba in the middle of everything and starts it again.
    fn crash(&mut self) -> Vec<Notice> {
        let (state, notices) = State::open(
            self.folder.path(),
            from_file(&self.file),
            digest(self.file.as_bytes()).into(),
            self.now,
        );
        self.state = state;
        notices
    }
}

fn card() -> Document {
    design(&[
        json!({"id": "card0001", "type": "frame", "x": 5, "fill": "#FF0000", "children": [
            {"id": "t1tle001", "type": "text", "text": "Rent"},
            {"id": "am0unt01", "type": "text", "text": "$450.00"},
        ]}),
        json!({"id": "0ther001", "type": "frame"}),
    ])
}

#[test]
fn a_change_is_noted_with_its_author() {
    let mut bench = Bench::new(&card());
    assert!(bench.state.is_saved());
    let claude = agent("Claude");
    let done = bench
        .update(&claude, "card0001", &json!({"x": 40}))
        .unwrap();
    let made = done.made.unwrap();
    assert_eq!((made.note.revision, &made.note.by), (1, &claude));
    assert_eq!(&*made.note.what, "Changed card0001");
    assert_eq!(done.now.revision, 1);
    assert!(done.news.is_none());
    assert!(!bench.state.is_saved());
    assert_eq!(bench.get("card0001", Key::X), json!(40));
    // Changing nothing makes no version.
    let done = bench
        .update(&claude, "card0001", &json!({"x": 40}))
        .unwrap();
    assert!(done.made.is_none());
    assert_eq!(bench.state.now().revision, 1);
}

#[test]
fn an_agent_cannot_undo_what_it_has_not_seen() {
    let mut bench = Bench::new(&card());
    let (user, claude) = (Author::User, agent("Claude"));
    assert!(bench.state.look(&claude).is_none());
    bench
        .update(&user, "card0001", &json!({"fill": "#0000FF"}))
        .unwrap();
    let stopped = bench
        .update(&claude, "card0001", &json!({"fill": "#00FF00", "x": 8}))
        .unwrap_err();
    assert_eq!(
        stopped.to_string(),
        "this would undo what others did: `fill` of layer card0001 (changed by the user)"
    );
    let Stopped::Refused(refused) = stopped else {
        panic!("it should say what it would undo");
    };
    let news = refused.news.unwrap();
    assert_eq!((news.seen.revision, news.now.revision), (0, 1));
    assert_eq!(news.changes.len(), 1);
    // Nothing of it was done.
    assert_eq!(bench.get("card0001", Key::X), json!(5));
    assert_eq!(bench.get("card0001", Key::Fill), json!("#0000FF"));
    // Now it knows, so it may.
    let done = bench
        .update(&claude, "card0001", &json!({"fill": "#00FF00"}))
        .unwrap();
    assert!(done.news.is_none());
    assert_eq!(bench.get("card0001", Key::Fill), json!("#00FF00"));
}

#[test]
fn what_does_not_clash_goes_through_and_brings_the_news() {
    let mut bench = Bench::new(&card());
    let (user, claude, codex) = (Author::User, agent("Claude"), agent("Codex"));
    bench.state.look(&claude);
    bench
        .update(&user, "t1tle001", &json!({"text": "Rent, January"}))
        .unwrap();
    bench
        .update(&codex, "0ther001", &json!({"gap": 4}))
        .unwrap();
    let done = bench
        .update(&claude, "card0001", &json!({"fill": "#00FF00"}))
        .unwrap();
    let news = done.news.unwrap();
    let by: Vec<String> = news
        .changes
        .iter()
        .map(|made| made.note.by.to_string())
        .collect();
    assert_eq!(by, ["the user", "Codex"]);
    assert!(bench.state.look(&claude).is_none());
    // The user is never told, because they see it happen.
    assert!(bench.state.look(&user).is_none());
}

#[test]
fn says_who_worked_inside_what_would_go() {
    let mut bench = Bench::new(&card());
    let (user, claude, codex) = (Author::User, agent("Claude"), agent("Codex"));
    bench.state.look(&claude);
    bench
        .update(&codex, "am0unt01", &json!({"text": "$460.00"}))
        .unwrap();
    bench.update(&user, "0ther001", &json!({"gap": 4})).unwrap();
    let remove = |draft: &mut Draft| {
        draft.remove(&path("card0001"), Users::Refuse).unwrap();
    };
    let stopped = bench.try_edit(&claude, "", remove).unwrap_err();
    assert_eq!(
        stopped.to_string(),
        "this would undo what others did: layer card0001, which it removes (changed by Codex)"
    );
    bench.try_edit(&claude, "", remove).unwrap();
}

#[test]
fn an_edit_made_from_an_older_version_is_brought_up_to_date() {
    let mut bench = Bench::new(&card());
    let (user, claude) = (Author::User, agent("Claude"));
    let from = bench.state.now().clone();
    bench
        .update(&user, "card0001", &json!({"fill": "#0000FF"}))
        .unwrap();
    // While that happened, Claude was making two edits.
    let done = bench
        .try_edit_from(from.clone(), &claude, "", |draft| {
            draft
                .update(&path("card0001"), &map(&json!({"x": 40})))
                .unwrap();
        })
        .unwrap();
    assert_eq!(done.now.revision, 2);
    assert_eq!(bench.get("card0001", Key::Fill), json!("#0000FF"));
    let stopped = bench
        .try_edit_from(from, &claude, "", |draft| {
            draft
                .update(&path("card0001"), &map(&json!({"fill": "#00FF00"})))
                .unwrap();
        })
        .unwrap_err();
    assert!(matches!(stopped, Stopped::Stale), "{stopped}");
    assert_eq!(bench.get("card0001", Key::Fill), json!("#0000FF"));
}

#[test]
fn everyone_takes_back_their_own() {
    let mut bench = Bench::new(&card());
    let (user, claude) = (Author::User, agent("Claude"));
    bench.update(&user, "card0001", &json!({"x": 10})).unwrap();
    bench
        .update(&claude, "0ther001", &json!({"gap": 4}))
        .unwrap();
    bench.update(&user, "card0001", &json!({"x": 20})).unwrap();
    let [undo, redo] = bench.state.next_steps(&user);
    assert_eq!((undo.as_deref(), redo), (Some("Changed card0001"), None));

    let undone = bench.undo(&user).unwrap();
    assert_eq!(undone.kept, []);
    assert_eq!(&*undone.made.note.what, "Changed card0001");
    assert_eq!(undone.made.note.turn, Turn::Undo(1));
    assert_eq!(bench.get("card0001", Key::X), json!(10));
    assert_eq!(bench.get("0ther001", Key::Gap), json!(4));
    bench.undo(&user).unwrap();
    assert_eq!(bench.get("card0001", Key::X), json!(5));
    assert!(bench.undo(&user).is_none());
    bench.redo(&user).unwrap();
    bench.redo(&user).unwrap();
    assert!(bench.redo(&user).is_none());
    assert_eq!(bench.get("card0001", Key::X), json!(20));
    bench.undo(&claude).unwrap();
    assert_eq!(bench.get("0ther001", Key::Gap), Json::Null);
    assert_eq!(bench.get("card0001", Key::X), json!(20));
}

#[test]
fn an_agents_undo_leaves_what_others_changed_since() {
    let mut bench = Bench::new(&card());
    let (user, claude) = (Author::User, agent("Claude"));
    bench
        .update(&claude, "card0001", &json!({"x": 10, "fill": "#00FF00"}))
        .unwrap();
    bench
        .update(&user, "card0001", &json!({"fill": "#0000FF"}))
        .unwrap();
    let undone = bench.undo(&claude).unwrap();
    assert_eq!(undone.kept, [Kept::Key(id("card0001"), Key::Fill)]);
    assert_eq!(bench.get("card0001", Key::X), json!(5));
    assert_eq!(bench.get("card0001", Key::Fill), json!("#0000FF"));
}

#[test]
fn a_step_without_effect_is_passed_over() {
    let mut bench = Bench::new(&card());
    let (user, claude) = (Author::User, agent("Claude"));
    bench.update(&user, "card0001", &json!({"x": 10})).unwrap();
    bench
        .update(&user, "card0001", &json!({"fill": "#00FF00"}))
        .unwrap();
    bench
        .update(&claude, "card0001", &json!({"fill": "#0000FF"}))
        .unwrap();
    let undone = bench.undo(&user).unwrap();
    assert_eq!(undone.made.note.turn, Turn::Undo(2));
    assert_eq!(bench.get("card0001", Key::X), json!(5));
    assert_eq!(bench.get("card0001", Key::Fill), json!("#0000FF"));
    assert!(bench.undo(&user).is_none());
}

#[test]
fn the_user_can_take_back_an_agents_step() {
    let mut bench = Bench::new(&card());
    let (user, claude) = (Author::User, agent("Claude"));
    bench
        .update(&claude, "card0001", &json!({"x": 10}))
        .unwrap();
    bench
        .update(&claude, "card0001", &json!({"x": 20}))
        .unwrap();
    let undone = bench.state.take_back(&user, &claude, NOW).unwrap();
    assert_eq!(undone.made.note.by, user);
    assert_eq!(bench.get("card0001", Key::X), json!(10));
    // The agent is told, and its own undo goes on from there.
    let news = bench.state.look(&claude).unwrap();
    assert_eq!(news.changes.len(), 1);
    bench.undo(&claude).unwrap();
    assert_eq!(bench.get("card0001", Key::X), json!(5));
    assert!(bench.undo(&claude).is_none());
    // Taking it back was the user's own step.
    let mut bench = Bench::new(&card());
    bench
        .update(&claude, "card0001", &json!({"x": 10}))
        .unwrap();
    bench.state.take_back(&user, &claude, NOW).unwrap();
    bench.undo(&user).unwrap();
    assert_eq!(bench.get("card0001", Key::X), json!(10));
}

#[test]
fn letters_of_a_word_are_one_step() {
    let mut bench = Bench::new(&card());
    let user = Author::User;
    let write = |bench: &mut Bench, text: &str, group: &str| {
        let from = bench.state.now().clone();
        let mut draft = Draft::new(&from.doc);
        draft
            .update(&path("t1tle001"), &map(&json!({"text": text})))
            .unwrap();
        let edit = Edit {
            from,
            doc: draft.finish().0,
            what: "Wrote".into(),
            group: Some(group.into()),
            part_of: None,
        };
        bench.state.commit(&user, &edit, NOW).unwrap();
    };
    for text in ["B", "Bi", "Bil"] {
        write(&mut bench, text, "first");
    }
    write(&mut bench, "Bills", "second");
    bench.undo(&user).unwrap();
    assert_eq!(bench.get("t1tle001", Key::Text), json!("Bil"));
    // The group ended when something was taken back.
    write(&mut bench, "Bils", "second");
    bench.undo(&user).unwrap();
    assert_eq!(bench.get("t1tle001", Key::Text), json!("Bil"));
    bench.undo(&user).unwrap();
    assert_eq!(bench.get("t1tle001", Key::Text), json!("Rent"));
    assert!(bench.undo(&user).is_none());
}

#[test]
fn what_comes_late_is_taken_back_with_what_it_belongs_to() {
    for crashes in [false, true] {
        let mut bench = Bench::new(&card());
        let (user, claude) = (Author::User, agent("Claude"));
        bench
            .update(&claude, "card0001", &json!({"fill": "#EEEEEE"}))
            .unwrap();
        bench
            .update(&claude, "card0001", &json!({"x": 10}))
            .unwrap();
        bench.update(&user, "0ther001", &json!({"gap": 4})).unwrap();
        let done = bench.update_late(&claude, 1, "card0001", &json!({"fill": "#0000FF"}));
        assert_eq!(done.made.unwrap().note.turn, Turn::With(1));
        if crashes {
            bench.crash();
        }
        let [undo, _] = bench.state.next_steps(&claude);
        assert_eq!(undo.as_deref(), Some("Changed card0001"));

        // What came last isn't what was done last.
        bench.undo(&claude).unwrap();
        assert_eq!(bench.get("card0001", Key::X), json!(5));
        assert_eq!(bench.get("card0001", Key::Fill), json!("#0000FF"));
        let undone = bench.undo(&claude).unwrap();
        assert_eq!(undone.kept, []);
        assert_eq!(bench.get("card0001", Key::Fill), json!("#FF0000"));
        assert!(bench.undo(&claude).is_none());
        assert_eq!(bench.get("0ther001", Key::Gap), json!(4));

        if crashes {
            bench.crash();
        }
        bench.redo(&claude).unwrap();
        assert_eq!(bench.get("card0001", Key::Fill), json!("#0000FF"));
        bench.redo(&claude).unwrap();
        assert_eq!(bench.get("card0001", Key::X), json!(10));
        assert!(bench.redo(&claude).is_none());
    }
}

#[test]
fn what_comes_late_can_be_made_again_after_an_undo() {
    let mut bench = Bench::new(&card());
    let claude = agent("Claude");
    bench
        .update(&claude, "card0001", &json!({"fill": "#EEEEEE"}))
        .unwrap();
    bench
        .update(&claude, "card0001", &json!({"x": 10}))
        .unwrap();
    bench.undo(&claude).unwrap();
    bench.update_late(&claude, 1, "card0001", &json!({"fill": "#0000FF"}));
    bench.redo(&claude).unwrap();
    assert_eq!(bench.get("card0001", Key::X), json!(10));
    assert_eq!(bench.get("card0001", Key::Fill), json!("#0000FF"));
}

#[test]
fn whoever_gets_something_late_still_hears_what_others_did() {
    let mut bench = Bench::new(&card());
    let (user, claude) = (Author::User, agent("Claude"));
    bench
        .update(&claude, "card0001", &json!({"fill": "#EEEEEE"}))
        .unwrap();
    bench
        .update(&user, "t1tle001", &json!({"text": "Bills"}))
        .unwrap();
    let done = bench.update_late(&claude, 1, "card0001", &json!({"fill": "#0000FF"}));
    assert!(done.news.is_none(), "nobody is looking");

    // It knows its own part, so it may go on with it.
    let done = bench
        .update(&claude, "card0001", &json!({"fill": "#0000EE"}))
        .unwrap();
    let news = done.news.expect("what the user wrote");
    assert_eq!(news.changes.len(), 1);
    assert_eq!(news.changes[0].note.by, user);

    // What it hasn't heard of, it can't write over.
    bench
        .update(&user, "t1tle001", &json!({"text": "All bills"}))
        .unwrap();
    bench.update_late(&claude, 1, "card0001", &json!({"fill": "#0000FF"}));
    let refused = bench
        .update(&claude, "t1tle001", &json!({"text": "Rent"}))
        .unwrap_err();
    assert!(matches!(refused, Stopped::Refused(_)), "{refused}");
}

#[test]
fn a_crash_loses_nothing_and_undo_still_works() {
    let mut bench = Bench::new(&card());
    let user = Author::User;
    bench.update(&user, "card0001", &json!({"x": 10})).unwrap();
    bench.save();
    assert_eq!(bench.crash(), []);
    assert_eq!(bench.get("card0001", Key::X), json!(10));
    bench.update(&user, "card0001", &json!({"x": 20})).unwrap();
    bench.update(&user, "card0001", &json!({"x": 30})).unwrap();
    assert_eq!(bench.crash(), [Notice::Recovered(2)]);
    assert_eq!(bench.get("card0001", Key::X), json!(30));
    assert_eq!(bench.state.now().revision, 3);
    assert!(!bench.state.is_saved());
    for x in [20, 10, 5] {
        bench.undo(&user).unwrap();
        assert_eq!(bench.get("card0001", Key::X), json!(x));
    }
    assert!(bench.undo(&user).is_none());
    bench.crash();
    bench.redo(&user).unwrap();
    assert_eq!(bench.get("card0001", Key::X), json!(10));
}

#[test]
fn a_crash_right_after_the_first_change_loses_nothing() {
    let mut bench = Bench::new(&card());
    bench
        .update(&Author::User, "card0001", &json!({"x": 10}))
        .unwrap();
    assert_eq!(bench.crash(), [Notice::Recovered(1)]);
    assert_eq!(bench.get("card0001", Key::X), json!(10));
    assert_eq!(bench.version(0), Ok(card()));
    // Not even when another program changes the file before Zoba is back.
    bench.file = changed(&bench.file, "0ther001", &json!({"gap": 7}));
    assert_eq!(bench.crash(), [Notice::Recovered(1)]);
    assert_eq!(bench.get("card0001", Key::X), json!(10));
    assert_eq!(bench.get("0ther001", Key::Gap), json!(7));
}

#[test]
fn a_crash_while_saving_leaves_the_old_file_or_the_new() {
    for written in [false, true] {
        let mut bench = Bench::new(&card());
        bench
            .update(&Author::User, "card0001", &json!({"x": 10}))
            .unwrap();
        bench.save();
        bench
            .update(&Author::User, "card0001", &json!({"x": 20}))
            .unwrap();
        let file = bench.start_saving();
        let expected = if written {
            bench.file = file;
            vec![]
        } else {
            vec![Notice::Recovered(1)]
        };
        assert_eq!(bench.crash(), expected);
        assert_eq!(bench.get("card0001", Key::X), json!(20));
        assert_eq!(bench.state.is_saved(), written);
        // And another one during the next save.
        bench
            .update(&Author::User, "card0001", &json!({"x": 30}))
            .unwrap();
        bench.start_saving();
        let unsaved = if written { 1 } else { 2 };
        assert_eq!(bench.crash(), [Notice::Recovered(unsaved)]);
        assert_eq!(bench.get("card0001", Key::X), json!(30));
        assert_eq!(bench.state.now().revision, 3, "nobody else changed it");
    }
}

#[test]
fn a_part_that_starts_during_a_save_knows_of_it() {
    let mut bench = Bench::new(&card());
    let user = Author::User;
    bench.update(&user, "card0001", &json!({"x": 10})).unwrap();
    bench.file = bench.start_saving();
    // It is midnight before the save is done.
    bench.now += 86_400_000;
    bench.update(&user, "card0001", &json!({"x": 20})).unwrap();
    assert_eq!(Past::of(bench.folder.path()).unwrap().parts.len(), 2);
    assert_eq!(bench.crash(), [Notice::Recovered(1)]);
    assert_eq!(bench.state.now().revision, 2);
    assert_eq!(bench.get("card0001", Key::X), json!(20));
}

/// Another program changed a file while it was changed here too. All that
/// was written down of that is there after a crash, or nothing is.
#[test]
fn a_crash_halfway_through_taking_in_a_file_undoes_nothing() {
    let mut bench = Bench::new(&card());
    bench.save();
    bench
        .update(&Author::User, "card0001", &json!({"x": 10}))
        .unwrap();
    let log = Past::of(bench.folder.path()).unwrap().head().unwrap().log;
    let log = log.unwrap().0;
    let before = fs::read(&log).unwrap();
    bench.file = changed(&bench.file, "card0001", &json!({"x": 99}));
    let hash = digest(bench.file.as_bytes()).into();
    bench.state.merge(from_file(&bench.file), hash, NOW);
    let after = fs::read(&log).unwrap();
    assert!(after.starts_with(&before));
    let lines = after[before.len()..].iter().filter(|byte| **byte == b'\n');
    assert_eq!(lines.count(), 3, "theirs, that it was theirs, and ours");
    // They went there together, so only these two can be found.
    for found in [before, after] {
        fs::write(&log, found).unwrap();
        bench.crash();
        assert_eq!(bench.get("card0001", Key::X), json!(10));
        assert_eq!(bench.version(2), Ok(from_file(&bench.file)));
        assert_eq!(bench.state.now().revision, 3);
    }
}

#[test]
fn an_older_file_put_back_on_purpose_stays() {
    let mut bench = Bench::new(&card());
    let user = Author::User;
    bench.save();
    bench.update(&user, "card0001", &json!({"x": 10})).unwrap();
    bench.save();
    let committed = bench.file.clone();
    bench.update(&user, "card0001", &json!({"x": 20})).unwrap();
    bench.save();
    // `git checkout` while Zoba is closed. The log knows this file, and
    // still it is no crash.
    bench.file = committed;
    assert_eq!(bench.crash(), []);
    assert_eq!(bench.get("card0001", Key::X), json!(10));
    assert!(bench.state.is_saved());
    let note = bench.state.notes.last().unwrap();
    assert_eq!(note.by, Author::Outside);
    // And it can be taken back.
    bench.state.take_back(&user, &Author::Outside, NOW).unwrap();
    assert_eq!(bench.get("card0001", Key::X), json!(20));
}

/// The file as it would be with this change by another program.
fn changed(file: &str, layer: &str, keys: &Json) -> String {
    let mut draft = Draft::new(&from_file(file));
    draft.update(&path(layer), &map(keys)).unwrap();
    as_file(&draft.finish().0)
}

#[test]
fn both_changes_stay_when_they_do_not_clash() {
    for open in [false, true] {
        let mut bench = Bench::new(&card());
        bench.save();
        bench
            .update(&Author::User, "card0001", &json!({"x": 10}))
            .unwrap();
        bench.file = changed(&bench.file, "t1tle001", &json!({"text": "Rent, January"}));
        if open {
            let hash = digest(bench.file.as_bytes()).into();
            let notice = bench.state.merge(from_file(&bench.file), hash, NOW);
            assert_eq!(notice, None);
        } else {
            assert_eq!(bench.crash(), [Notice::Recovered(1)]);
        }
        assert_eq!(bench.get("card0001", Key::X), json!(10));
        assert_eq!(bench.get("t1tle001", Key::Text), json!("Rent, January"));
        assert!(!bench.state.is_saved());
        // After another crash it is all still there.
        bench.crash();
        assert_eq!(bench.get("card0001", Key::X), json!(10));
        assert_eq!(bench.get("t1tle001", Key::Text), json!("Rent, January"));
    }
}

#[test]
fn where_both_changed_the_same_thing_ours_stays_and_theirs_is_kept() {
    let mut bench = Bench::new(&card());
    bench.save();
    bench
        .update(&Author::User, "card0001", &json!({"x": 10}))
        .unwrap();
    bench.file = changed(
        &bench.file,
        "card0001",
        &json!({"x": 99, "fill": "#0000FF"}),
    );
    let notices = bench.crash();
    let kept = vec![Kept::Key(id("card0001"), Key::X)];
    assert_eq!(notices, [Notice::Recovered(1), Notice::Merged(kept)]);
    assert_eq!(
        notices[1].to_string(),
        "another program changed the file as well. Kept as it was here: `x` of layer card0001"
    );
    assert_eq!(bench.get("card0001", Key::X), json!(10));
    assert_eq!(bench.get("card0001", Key::Fill), json!("#0000FF"));
    let theirs = bench.version(2).unwrap();
    assert_eq!(theirs, from_file(&bench.file));
    assert_eq!(bench.version(3).unwrap(), *bench.doc());
    // After a crash right now, the file is known to be version 2.
    assert_eq!(bench.crash(), [Notice::Recovered(1)]);
    assert_eq!(bench.get("card0001", Key::X), json!(10));
}

#[test]
fn a_file_that_only_looks_different_changes_nothing() {
    let mut bench = Bench::new(&card());
    bench.file = bench.file.replace("\"x\":5", "\"x\": 5");
    let hash: Arc<str> = digest(bench.file.as_bytes()).into();
    bench.state.merge(from_file(&bench.file), hash, NOW);
    assert_eq!(bench.state.now().revision, 0);
    assert!(bench.state.is_saved());
    assert_eq!(bench.crash(), []);
}

#[test]
fn a_damaged_history_starts_again_from_the_file() {
    let mut bench = Bench::new(&card());
    let user = Author::User;
    for x in 1..=4 {
        bench.update(&user, "card0001", &json!({"x": x})).unwrap();
    }
    bench.save();
    bench.crash();
    let past = Past::of(bench.folder.path()).unwrap();
    let log = past.parts[0].log.clone().unwrap();
    let text = fs::read_to_string(&log).unwrap();
    fs::write(&log, text.replacen("\"r\":2", "\"r\":\"\"", 1)).unwrap();
    assert_eq!(bench.crash(), [Notice::NewHistory]);
    assert_eq!(bench.get("card0001", Key::X), json!(4));
    assert_eq!(bench.state.now().revision, 6);
    bench.update(&user, "card0001", &json!({"x": 5})).unwrap();
    assert_eq!(bench.crash(), [Notice::Recovered(1)]);
    assert_eq!(bench.get("card0001", Key::X), json!(5));
    // The same when what it starts from is gone, and the file is new.
    let mut bench = Bench::new(&card());
    bench.update(&user, "card0001", &json!({"x": 1})).unwrap();
    let past = Past::of(bench.folder.path()).unwrap();
    fs::remove_file(past.parts[0].base.as_ref().unwrap()).unwrap();
    bench.file = changed(&bench.file, "card0001", &json!({"x": 9}));
    assert_eq!(bench.crash(), [Notice::NewHistory]);
    assert_eq!(bench.get("card0001", Key::X), json!(9));
}

#[test]
fn a_first_change_that_was_cut_short_leaves_what_it_started_from() {
    // Zoba was stopped after it wrote the whole version, and before its log.
    let cut_short = || {
        let mut bench = Bench::new(&card());
        bench
            .update(&Author::User, "card0001", &json!({"x": 1}))
            .unwrap();
        let past = Past::of(bench.folder.path()).unwrap();
        fs::remove_file(past.parts[0].log.as_ref().unwrap()).unwrap();
        bench
    };
    let mut bench = cut_short();
    assert_eq!(bench.crash(), []);
    assert_eq!(bench.state.now().revision, 0);
    assert_eq!(bench.get("card0001", Key::X), json!(5));
    assert!(bench.state.is_saved());
    // When another program changed the file before Zoba was back, it can still
    // be seen what it was.
    let mut bench = cut_short();
    bench.file = changed(&bench.file, "card0001", &json!({"x": 9}));
    assert_eq!(bench.crash(), []);
    assert_eq!(bench.get("card0001", Key::X), json!(9));
    assert_eq!(bench.state.now().revision, 1);
    assert_eq!(bench.version(0).unwrap(), card());
}

#[test]
fn undo_reaches_back_over_days() {
    let mut bench = Bench::new(&card());
    let user = Author::User;
    for x in 1..=3 {
        bench.now += 86_400_000;
        bench.update(&user, "card0001", &json!({"x": x})).unwrap();
        bench.save();
        bench.crash();
    }
    assert_eq!(Past::of(bench.folder.path()).unwrap().parts.len(), 3);
    for x in [2, 1, 5] {
        bench.undo(&user).unwrap();
        assert_eq!(bench.get("card0001", Key::X), json!(x));
    }
    assert!(bench.undo(&user).is_none());
    for x in [1, 2, 3] {
        bench.redo(&user).unwrap();
        assert_eq!(bench.get("card0001", Key::X), json!(x));
    }
}

#[test]
fn a_layer_that_comes_back_has_its_picture() {
    let photo = Asset::picture("photo.png", "image/png", (1, 1), vec![7; 64]);
    let mut bench = Bench::new(&card());
    let user = Author::User;
    let fill = json!({"paint": "image", "asset": photo.id.as_str()});
    bench
        .try_edit(&user, "Added a photo", |draft| {
            draft.add_asset(photo.clone());
            let layer = json!({"id": "ph0t0001", "type": "rect", "fill": fill});
            draft.insert_json(&path(PAGE), At::End, &layer).unwrap();
        })
        .unwrap();
    assert!(bench.state.fresh().contains(&photo.id));
    bench
        .try_edit(&user, "Removed it", |draft| {
            draft.remove(&path("ph0t0001"), Users::Refuse).unwrap();
        })
        .unwrap();
    bench.save();
    // The next time, nothing uses it, so the file leaves it out.
    bench.crash();
    let Moment { revision, doc } = bench.state.now().clone();
    bench.file = zoba_file::write(&doc.to_file(|_| false));
    let hash: Arc<str> = digest(bench.file.as_bytes()).into();
    bench
        .state
        .given(from_file(&bench.file), hash, revision, NOW);
    bench.crash();
    assert!(bench.doc().asset(&photo.id).is_none());
    bench.undo(&user).unwrap();
    assert_eq!(
        bench.doc().asset(&photo.id).map(|asset| (**asset).clone()),
        Some(photo)
    );
}

#[test]
fn what_an_agent_knew_goes_with_it() {
    let mut bench = Bench::new(&card());
    let (user, claude) = (Author::User, agent("Claude"));
    bench.state.look(&claude);
    bench.update(&user, "card0001", &json!({"x": 4})).unwrap();
    bench.state.forget(claude.key());
    assert!(bench.state.look(&claude).is_none());
}

#[test]
fn notices_read_well() {
    for (notice, words) in [
        (
            Notice::Problem(Problem {
                line: 4,
                what: "isn't JSON, so it was left out".to_owned(),
            }),
            "line 4: isn't JSON, so it was left out",
        ),
        (
            Notice::Recovered(1),
            "brought back 1 change that wasn't saved when Zoba stopped",
        ),
        (
            Notice::Recovered(3),
            "brought back 3 changes that weren't saved when Zoba stopped",
        ),
        (
            Notice::Merged(vec![Kept::Name, Kept::Var("ink".into())]),
            "another program changed the file as well. Kept as it was here: the design's name and variable `ink`",
        ),
        (
            Notice::NewHistory,
            "the history was damaged, so it starts again from the file",
        ),
    ] {
        assert_eq!(notice.to_string(), words);
    }
    assert_eq!(
        Stopped::Stale.to_string(),
        "the design changed while this edit was being made"
    );
    let two = Stopped::Refused(Box::new(Refused {
        clashes: vec![
            Clash {
                what: Wrote::Name,
                by: Some(Author::User),
            },
            Clash {
                what: Wrote::Var("ink".into()),
                by: None,
            },
        ],
        news: None,
    }));
    assert_eq!(
        two.to_string(),
        "this would undo what others did: the design's name (changed by the user) and variable `ink`"
    );
}

/// Something that can happen to an open design.
#[derive(Clone, Debug)]
enum Event {
    Edit(usize, zoba_doc::testing::Edit),
    /// A part of something that was done before.
    Late(usize, prop::sample::Index, zoba_doc::testing::Edit),
    Undo(usize),
    Redo(usize),
    TakeBack(usize),
    Look(usize),
    Save,
    /// Zoba stops during a save, before or after the file was written.
    CrashSaving(bool),
    Crash,
    /// Another program changes the file, while Zoba runs or while it doesn't.
    Outside(bool, zoba_doc::testing::Edit),
    Background,
    Tomorrow,
}

fn event() -> impl Strategy<Value = Event> {
    let who = 0_usize..3;
    let edit = || edits(1).prop_map(|mut all| all.remove(0));
    prop_oneof![
        10 => (who.clone(), edit()).prop_map(|(who, edit)| Event::Edit(who, edit)),
        3 => (who.clone(), any::<prop::sample::Index>(), edit())
            .prop_map(|(who, with, edit)| Event::Late(who, with, edit)),
        3 => who.clone().prop_map(Event::Undo),
        2 => who.clone().prop_map(Event::Redo),
        1 => who.clone().prop_map(Event::TakeBack),
        2 => who.prop_map(Event::Look),
        2 => Just(Event::Save),
        1 => any::<bool>().prop_map(Event::CrashSaving),
        2 => Just(Event::Crash),
        2 => (any::<bool>(), edit()).prop_map(|(open, edit)| Event::Outside(open, edit)),
        2 => Just(Event::Background),
        1 => Just(Event::Tomorrow),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 192,
        rng_seed: proptest::test_runner::RngSeed::Fixed(0x20B6),
        ..ProptestConfig::default()
    })]

    /// Whatever happens, and whenever Zoba stops: nothing that was confirmed
    /// is lost, every version can be had again, and the design holds
    /// together.
    #[test]
    fn nothing_confirmed_is_ever_lost(events in proptest::collection::vec(event(), 1..30)) {
        let mut bench = Bench::new(&card());
        let who = [Author::User, agent("Claude"), agent("Codex")];
        let mut versions = vec![(0, bench.doc().clone())];
        for (at, event) in events.iter().enumerate() {
            let seed = 5_000 + at as u64;
            match event {
                Event::Edit(by, edit) | Event::Late(by, _, edit) => {
                    let from = bench.state.now().clone();
                    let part_of = match event {
                        Event::Late(_, with, _) if from.revision > 0 => {
                            Some(with.index(versions.len()) as u64)
                        }
                        _ => None,
                    };
                    if let Some((doc, _)) = play(&from.doc, edit, seed) {
                        let edit = Edit { from, doc, what: "".into(), group: None, part_of };
                        let _ = bench.state.commit(&who[*by], &edit, bench.now);
                    }
                }
                Event::Undo(by) => {
                    bench.state.undo(&who[*by], bench.now);
                }
                Event::Redo(by) => {
                    bench.state.redo(&who[*by], bench.now);
                }
                Event::TakeBack(whose) => {
                    bench.state.take_back(&Author::User, &who[*whose], bench.now);
                }
                Event::Look(by) => {
                    bench.state.look(&who[*by]);
                }
                Event::Save => bench.save(),
                Event::Background => bench.write_bases(),
                Event::Crash | Event::CrashSaving(_) => {
                    let before = bench.state.now().clone();
                    if let Event::CrashSaving(written) = event {
                        bench.write_bases();
                        let file = bench.start_saving();
                        if *written {
                            bench.file = file;
                        }
                    }
                    let notices = bench.crash();
                    prop_assert!(!notices.contains(&Notice::NewHistory));
                    prop_assert_eq!(&before.doc, bench.doc());
                    prop_assert_eq!(before.revision, bench.state.now().revision);
                }
                Event::Outside(open, edit) => {
                    let Some((theirs, _)) = play(&from_file(&bench.file), edit, seed) else {
                        continue;
                    };
                    bench.file = as_file(&theirs);
                    if *open {
                        let hash = digest(bench.file.as_bytes()).into();
                        bench.state.merge(from_file(&bench.file), hash, bench.now);
                    } else {
                        prop_assert!(!bench.crash().contains(&Notice::NewHistory));
                    }
                }
                Event::Tomorrow => bench.now += 86_400_000,
            }
            bench.now += 1_000;
            let Moment { revision, doc } = bench.state.now().clone();
            prop_assert_eq!(doc.check(), Ok(()));
            if revision == 0 {
                // Nothing is written down before the first change.
                versions.clear();
            }
            if versions.last().is_none_or(|(last, _)| *last != revision) {
                versions.push((revision, doc));
            }
        }
        for (revision, doc) in versions {
            let found = bench.version(revision);
            // One that was made and gone again in one event isn't checked.
            prop_assert_eq!(found, Ok(doc), "version {}", revision);
        }
    }
}
