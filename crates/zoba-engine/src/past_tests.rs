//
//  Zoba
//  past_tests.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for making old versions again.

use proptest::prelude::*;
use serde_json::json;
use tempfile::{TempDir, tempdir};
use zoba_doc::{
    Delta,
    testing::{design, edits, play},
};

use super::*;
use crate::{
    Author, Turn,
    log::{Entry, Mark, Writer, line, part_path},
    shelf::pack,
};

const NOW: i64 = 1_798_026_000_000;

fn note(revision: u64) -> Note {
    Note {
        revision,
        at: NOW,
        by: Author::User,
        what: "Changed it".into(),
        turn: Turn::New,
    }
}

fn mark(revision: u64) -> Mark {
    Mark {
        revision,
        hash: format!("hash{revision}").into(),
    }
}

/// Writes every change between these versions down, starting a part before
/// each version in `parts`.
fn written(all: &[Document], parts: &[usize]) -> (TempDir, Past) {
    let folder = tempdir().unwrap();
    let shelf = Shelf::in_folder(folder.path());
    let mut log = None;
    for (at, pair) in all.windows(2).enumerate() {
        if at == 0 || parts.contains(&at) {
            let from = at as u64;
            let at = NOW + from.cast_signed();
            let base = part_path(folder.path(), from, at, "zob.gz");
            shelf.write_version(&base, &pair[0]).unwrap();
            let path = part_path(folder.path(), from, at, "jsonl");
            log = Some(Writer::start(&path, from, at, &Marks::default()).unwrap());
        }
        let change = Delta::between(&pair[0], &pair[1]).record(|asset| shelf.keep(asset));
        let note = note(at as u64 + 1);
        let entry = Entry::Change {
            note: &note,
            change: &change,
        };
        let log = log.as_mut().unwrap();
        log.put(&line(&entry).unwrap()).unwrap();
    }
    let past = Past::of(folder.path()).unwrap();
    (folder, past)
}

/// A design that is moved a step to the right each time.
fn walk(steps: u32) -> Vec<Document> {
    (0..=steps)
        .map(|x| design(&[json!({"id": "card0001", "type": "rect", "x": x, "w": 10, "h": 10})]))
        .collect()
}

#[test]
fn a_folder_nobody_changed_has_no_head() {
    let folder = tempdir().unwrap();
    fs::write(folder.path().join("design.json"), "{}").unwrap();
    fs::write(folder.path().join("12-what.zob.gz"), "").unwrap();
    fs::write(folder.path().join("00000001-12.other"), "").unwrap();
    let past = Past::of(folder.path()).unwrap();
    assert_eq!(past.parts, []);
    assert_eq!(past.head(), None);
    assert_eq!(past.version(0), Err(Lost::Gone(0)));
    assert!(Past::of(&folder.path().join("none")).is_err());
}

#[test]
fn every_version_can_be_had_across_parts() {
    let all = walk(6);
    let (_folder, past) = written(&all, &[2, 5]);
    assert_eq!(past.parts.len(), 3);
    for (at, doc) in all.iter().enumerate() {
        assert_eq!(past.version(at as u64).as_ref(), Ok(doc), "{at}");
    }
    assert_eq!(past.version(7), Err(Lost::Gone(7)));
    let (before, after) = past.step(3).unwrap();
    assert_eq!((&before, &after), (&all[2], &all[3]));
    assert_eq!(past.step(0), Err(Lost::Gone(0)));
    let notes: Vec<u64> = Past::notes(&past.parts[1])
        .iter()
        .map(|note| note.revision)
        .collect();
    assert_eq!(notes, [3, 4, 5]);
    let head = past.head().unwrap();
    assert_eq!((head.revision, head.free), (6, 7));
    assert_eq!(head.notes, [note(6)]);
}

#[test]
fn a_missing_or_damaged_base_falls_back_to_the_one_before() {
    let all = walk(6);
    let (_folder, past) = written(&all, &[2, 5]);
    fs::write(past.parts[2].base.as_ref().unwrap(), "damaged").unwrap();
    assert_eq!(past.version(6).as_ref(), Ok(&all[6]));
    fs::remove_file(past.parts[1].base.as_ref().unwrap()).unwrap();
    let past = Past {
        parts: past
            .parts
            .iter()
            .cloned()
            .map(|mut part| {
                part.base = part.base.filter(|base| base.exists());
                part
            })
            .collect(),
        ..past
    };
    assert_eq!(past.version(6).as_ref(), Ok(&all[6]));
    fs::write(past.parts[0].base.as_ref().unwrap(), "damaged").unwrap();
    let error = past.version(6).unwrap_err().to_string();
    assert!(
        error.starts_with("version 6 can't be made again"),
        "{error}"
    );
}

#[test]
fn packed_logs_are_read_too() {
    let all = walk(4);
    let (folder, past) = written(&all, &[2]);
    let log = past.parts[0].log.clone().unwrap();
    let packed = part_path(folder.path(), 0, NOW, "jsonl.gz");
    fs::write(&packed, pack(&fs::read(&log).unwrap()).unwrap()).unwrap();
    // While both are there, the first one counts.
    assert_eq!(
        Past::of(folder.path()).unwrap().parts[0].log,
        Some(log.clone())
    );
    fs::remove_file(&log).unwrap();
    let past = Past::of(folder.path()).unwrap();
    assert_eq!(past.parts[0].log, Some(packed));
    assert_eq!(past.version(4).as_ref(), Ok(&all[4]));
}

#[test]
fn a_gap_is_never_skipped() {
    let all = walk(4);
    let (_folder, past) = written(&all, &[]);
    let log = past.parts[0].log.clone().unwrap();
    let text = fs::read_to_string(&log).unwrap();
    let lines: Vec<&str> = text
        .lines()
        .filter(|line| !line.contains("\"r\":3"))
        .collect();
    fs::write(&log, lines.join("\n") + "\n").unwrap();
    assert_eq!(past.version(2).as_ref(), Ok(&all[2]));
    let error = past.version(4).unwrap_err().to_string();
    assert!(error.ends_with("change 3 is missing"), "{error}");
    // Nor is a change that makes no sense.
    fs::write(&log, text.replace("\"layer\":\"card0001\"", "\"layer\":4")).unwrap();
    assert!(matches!(past.version(1), Err(Lost::Damaged(1, _))));
}

#[test]
fn the_head_knows_what_the_file_was_given() {
    let all = walk(2);
    let (folder, past) = written(&all, &[]);
    let path = past.parts[0].log.clone().unwrap();
    let mut log = Writer::resume(&path, NOW).unwrap();
    let mut put = |entry: &Entry| log.put(&line(entry).unwrap()).unwrap();
    let head = |folder: &TempDir| Past::of(folder.path()).unwrap().head().unwrap();
    put(&Entry::Saving { saving: &mark(1) });
    put(&Entry::Saved { saved: &mark(1) });
    put(&Entry::Saving { saving: &mark(2) });
    let marks = head(&folder).marks;
    assert_eq!((marks.saved, marks.saving), (Some(mark(1)), Some(mark(2))));
    put(&Entry::Mixed { mixed: &mark(2) });
    assert_eq!(head(&folder).marks.mixed, Some(mark(2)));
    put(&Entry::Saved { saved: &mark(2) });
    let now = head(&folder);
    let mut marks = Marks::default();
    marks.saved(mark(2));
    assert_eq!((&now.marks, now.fit), (&marks, Fit::Whole));
    assert_eq!(now.log, Some((path, NOW)));
    // The next part starts with it.
    marks.saving(mark(3));
    let next = part_path(folder.path(), 2, NOW + 1, "jsonl");
    Writer::start(&next, 2, NOW + 1, &marks).unwrap();
    let now = head(&folder);
    assert_eq!((now.revision, now.from, &now.marks), (2, 2, &marks));
    assert_eq!(now.notes, []);
    // Nothing more goes into it, because its whole version was never written.
    assert_eq!(now.log, None);
}

#[test]
fn a_log_that_was_only_being_started_has_nothing_in_it() {
    let all = walk(4);
    let (folder, past) = written(&all, &[2]);
    let whole = past.head().unwrap();
    for (at, begun) in [(10, ""), (11, "{\"log\":1,\"fr"), (12, "\0\0\0\0")] {
        let path = part_path(folder.path(), 4, NOW + at, "jsonl");
        fs::write(path, begun).unwrap();
        let past = Past::of(folder.path()).unwrap();
        assert_eq!(past.parts.len(), 2, "{at}");
        assert_eq!(past.head().as_ref(), Some(&whole), "{at}");
        assert_eq!(past.version(4).as_ref(), Ok(&all[4]), "{at}");
    }
}

#[test]
fn a_whole_version_without_its_log_goes_on_from_there() {
    let all = walk(4);
    let (folder, past) = written(&all, &[4]);
    let log = past.parts[0].log.clone().unwrap();
    let mut log = Writer::resume(&log, NOW).unwrap();
    let saved = Entry::Saved { saved: &mark(3) };
    log.put(&line(&saved).unwrap()).unwrap();
    let base = part_path(folder.path(), 4, NOW + 9, "zob.gz");
    past.shelf.write_version(&base, &all[4]).unwrap();
    let past = Past::of(folder.path()).unwrap();
    let head = past.head().unwrap();
    assert_eq!((head.revision, head.log, head.notes), (4, None, vec![]));
    // The part before it knows about the file.
    assert_eq!(head.marks.saved, Some(mark(3)));
    assert_eq!(past.version(4).as_ref(), Ok(&all[4]));
}

#[test]
fn a_new_version_gets_a_number_nothing_has() {
    let (folder, past) = written(&walk(5), &[]);
    let log = past.parts[0].log.clone().unwrap();
    let text = fs::read_to_string(&log).unwrap();
    fs::write(&log, text.replace("\"r\":3", "\"r\":oops")).unwrap();
    let head = past.head().unwrap();
    assert_eq!((head.revision, head.free), (2, 7));
    assert_eq!(head.fit, Fit::Damaged);
    fs::write(&log, "nonsense").unwrap();
    assert_eq!(past.head().unwrap().fit, Fit::Torn);
    // A log that can't be read at all.
    fs::remove_file(&log).unwrap();
    fs::create_dir(&log).unwrap();
    let head = past.head().unwrap();
    assert_eq!((head.revision, head.fit), (0, Fit::Damaged));
    assert_eq!(Past::notes(&past.parts[0]), []);
    assert!(matches!(past.version(1), Err(Lost::Damaged(1, _))));
    // Or that was thrown away, which leaves what it started from.
    fs::remove_dir(&log).unwrap();
    let head = Past::of(folder.path()).unwrap().head().unwrap();
    assert_eq!((head.revision, head.fit), (0, Fit::Whole));
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 48,
        rng_seed: proptest::test_runner::RngSeed::Fixed(0x20B5),
        ..ProptestConfig::default()
    })]

    /// Whatever was done to a design, every version comes back exactly, and
    /// a log that was cut short gives every version up to the cut.
    #[test]
    fn any_design_can_be_had_again(
        all in edits(24),
        parts in proptest::collection::vec(1_usize..24, 0..3),
        cut in any::<proptest::sample::Index>(),
    ) {
        let mut versions = vec![design(&[json!({"id": "card0001", "type": "frame"})])];
        for (at, edit) in all.iter().enumerate() {
            if let Some((next, _)) = play(versions.last().unwrap(), edit, at as u64 + 1_000) {
                versions.push(next);
            }
        }
        prop_assume!(versions.len() > 1);
        let (_folder, past) = written(&versions, &parts);
        for (at, doc) in versions.iter().enumerate() {
            prop_assert_eq!(past.version(at as u64), Ok(doc.clone()));
        }

        let last = past.parts.last().unwrap();
        let log = last.log.as_ref().unwrap();
        let bytes = fs::read(log).unwrap();
        fs::write(log, &bytes[..cut.index(bytes.len())]).unwrap();
        let head = past.head().unwrap();
        prop_assert_ne!(head.fit, Fit::Damaged);
        let doc = &versions[usize::try_from(head.revision).unwrap()];
        prop_assert_eq!(past.version(head.revision), Ok(doc.clone()));
    }
}
