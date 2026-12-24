//
//  Zoba
//  log_tests.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for writing a log and reading it again.

use std::fs;

use serde_json::json;
use tempfile::tempdir;

use super::*;

const NOW: i64 = 1_798_026_000_000;

fn note(revision: u64, turn: Turn) -> Note {
    Note {
        revision,
        at: NOW,
        by: Author::User,
        what: "Moved Card".into(),
        turn,
    }
}

fn mark(revision: u64) -> Mark {
    Mark {
        revision,
        hash: format!("hash{revision}").into(),
    }
}

fn marks() -> Marks {
    Marks {
        saved: Some(mark(2)),
        saving: Some(mark(3)),
        mixed: Some(mark(4)),
    }
}

/// A log with a few of everything.
fn written(folder: &Path) -> String {
    let change = json!({"layers": [{"layer": "card0001"}]});
    let change = change.as_object().unwrap();
    let path = part_path(folder, 4, NOW, "jsonl");
    let mut log = Writer::start(&path, 4, NOW, &marks()).unwrap();
    let mut put = |entry: &Entry| log.put(&line(entry).unwrap()).unwrap();
    for (revision, turn) in [
        (5, Turn::New),
        (6, Turn::More),
        (7, Turn::Undo(2)),
        (8, Turn::Redo(1)),
        (
            9,
            Turn::Back {
                whose: "s3ss10n1".into(),
                steps: 1,
            },
        ),
    ] {
        let note = &note(revision, turn);
        put(&Entry::Change { note, change });
    }
    put(&Entry::Saving { saving: &mark(9) });
    put(&Entry::Saved { saved: &mark(9) });
    put(&Entry::Mixed { mixed: &mark(9) });
    let text = fs::read_to_string(&path).unwrap();
    assert_eq!(log.size, text.len() as u64);
    text
}

fn words(line: &Line<'_>) -> String {
    match line {
        Line::Start(known) => {
            assert_eq!(*known, marks());
            "start".to_owned()
        }
        Line::Change(note, change) => {
            assert_eq!(*change, r#"{"layers":[{"layer":"card0001"}]}"#);
            assert_eq!((&note.by, &*note.what), (&Author::User, "Moved Card"));
            format!("{} {:?}", note.revision, note.turn)
        }
        Line::Saving(mark) => format!("saving {}", mark.hash),
        Line::Saved(mark) => format!("saved {}", mark.hash),
        Line::Mixed(mark) => format!("mixed {}", mark.hash),
    }
}

#[test]
fn lines_come_back_as_they_were() {
    let folder = tempdir().unwrap();
    let text = written(folder.path());
    let mut lines = Lines::of(&text);
    let all: Vec<String> = lines.by_ref().map(|line| words(&line)).collect();
    assert_eq!(
        all,
        [
            "start",
            "5 New",
            "6 More",
            "7 Undo(2)",
            "8 Redo(1)",
            r#"9 Back { whose: "s3ss10n1", steps: 1 }"#,
            "saving hash9",
            "saved hash9",
            "mixed hash9",
        ]
    );
    assert_eq!(lines.fit, Fit::Whole);
    // A step of its own says nothing about it, which saves room.
    assert_eq!(
        text.lines().nth(1).unwrap(),
        r#"{"r":5,"at":1798026000000,"by":"user","what":"Moved Card","change":{"layers":[{"layer":"card0001"}]}}"#
    );
}

#[test]
fn a_log_cut_anywhere_gives_every_line_before_the_cut() {
    let folder = tempdir().unwrap();
    let text = written(folder.path());
    for cut in 0..text.len() {
        let text = &text[..cut];
        let mut lines = Lines::of(text);
        let count = lines.by_ref().count();
        let whole = text.matches('\n').count();
        assert!(count == whole || count == whole + 1, "{cut}");
        let clean = text.is_empty() || text.ends_with('\n');
        let expected = if clean { Fit::Whole } else { Fit::Torn };
        assert_eq!(lines.fit, expected, "{cut}");
    }
}

#[test]
fn damage_in_the_middle_is_told_from_a_torn_end() {
    let folder = tempdir().unwrap();
    let text = written(folder.path());
    let fit = |text: &str| {
        let mut lines = Lines::of(text);
        (lines.by_ref().count(), lines.fit)
    };
    assert_eq!(
        fit(&text.replacen("\"r\":7", "\"r\":x", 1)),
        (3, Fit::Damaged)
    );
    assert_eq!(fit(&text.replacen("\"r\":7,", "", 1)), (3, Fit::Damaged));
    assert_eq!(
        fit(&text.replace("\"mixed\":{\"r\":9", "\"mixed\":{\"r")),
        (8, Fit::Torn)
    );
    // One from a later version of Zoba isn't understood, so it isn't used.
    assert_eq!(
        fit(&text.replace("\"log\":1", "\"log\":2")),
        (0, Fit::Damaged)
    );
    assert_eq!(fit("{}\n"), (0, Fit::Torn));
}

#[test]
fn a_part_goes_on_until_it_is_full_or_the_day_is_over() {
    let folder = tempdir().unwrap();
    let text = written(folder.path());
    let path = part_path(folder.path(), 4, NOW, "jsonl");
    let mut log = Writer::resume(&path, NOW).unwrap();
    assert_eq!(log.size, text.len() as u64);
    assert!(log.unsettled().is_none());
    log.put(&line(&Entry::Saved { saved: &mark(9) }).unwrap())
        .unwrap();
    assert!(log.unsettled().is_some());
    assert!(log.unsettled().is_none());
    assert_eq!(fs::read_to_string(&path).unwrap().lines().count(), 10);
    assert!(!log.is_full(NOW));
    assert!(log.is_full(NOW + 86_400_000));
    // The clock was set back.
    assert!(!log.is_full(NOW - 86_400_000));
    log.size = FULL;
    assert!(log.is_full(NOW));
    // A part is never started over another.
    assert!(Writer::start(&path, 4, NOW, &Marks::default()).is_err());
}

#[test]
fn marks_say_what_the_file_may_hold() {
    let mut marks = marks();
    // Whatever another program wrote took the place of what was being saved.
    marks.mixed(mark(5));
    assert_eq!((&marks.saving, &marks.mixed), (&None, &Some(mark(5))));
    marks.saving(mark(6));
    assert_eq!(marks.saved, Some(mark(2)));
    assert_eq!(marks.mixed, Some(mark(5)), "until the save is done");
    marks.saved(mark(6));
    let only = Marks {
        saved: Some(mark(6)),
        ..Marks::default()
    };
    assert_eq!(marks, only);
}

#[test]
fn a_change_says_what_it_did_to_another() {
    let says = |what: &str, turn: Turn| {
        let note = Note {
            revision: 1,
            at: 0,
            by: Author::User,
            what: what.into(),
            turn,
        };
        note.says().to_string()
    };
    let back = || Turn::Back {
        whose: "one".into(),
        steps: 1,
    };
    assert_eq!(says("Moved it", Turn::New), "Moved it");
    assert_eq!(says("Moved it", Turn::More), "Moved it");
    assert_eq!(says("Moved it", Turn::Undo(1)), "Took back “Moved it”");
    assert_eq!(says("Moved it", back()), "Took back “Moved it”");
    assert_eq!(says("Moved it", Turn::Redo(1)), "Brought back “Moved it”");
    // What takes something back can be taken back as well.
    let took = "Took back “Moved it”";
    assert_eq!(says(took, Turn::Undo(1)), "Brought back “Moved it”");
    assert_eq!(says(took, Turn::Redo(1)), took);
    assert_eq!(took_back("Brought back “Moved it”"), took);
    assert_eq!(took_back(took), "Brought back “Moved it”");
}
