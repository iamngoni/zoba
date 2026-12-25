//
//  Zoba
//  recorder_tests.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for writing changes down, also when that goes wrong.

use serde_json::json;
use tempfile::{TempDir, tempdir};
use zoba_doc::testing::design;

use super::*;
use crate::{Author, Turn, past::Past, testing::close};

const NOW: i64 = 1_798_026_000_000;

fn at(x: u32) -> Document {
    design(&[json!({"id": "card0001", "type": "rect", "x": x})])
}

fn note(revision: u64) -> Note {
    Note {
        revision,
        at: NOW,
        by: Author::User,
        what: "Moved Card".into(),
        turn: Turn::New,
    }
}

/// Makes the change that leads to a version.
fn change(recorder: &mut Recorder, revision: u32) {
    let (before, after) = (at(revision - 1), at(revision));
    let delta = Delta::between(&before, &after);
    recorder.change(&before, &note(revision.into()), &delta);
}

fn moment(revision: u32) -> Moment {
    Moment {
        revision: revision.into(),
        doc: at(revision),
    }
}

fn write_bases(recorder: &mut Recorder) {
    for base in recorder.bases() {
        base.write().unwrap();
    }
}

fn past(folder: &TempDir) -> Past {
    Past::of(&folder.path().join("design")).unwrap()
}

fn recorder(folder: &TempDir) -> Recorder {
    Recorder::new(&folder.path().join("design"), None, Marks::default())
}

#[test]
fn the_first_change_starts_a_part() {
    let folder = tempdir().unwrap();
    let mut recorder = recorder(&folder);
    assert!(!recorder.folder().exists());
    assert!(recorder.unsettled().is_none());
    change(&mut recorder, 1);
    change(&mut recorder, 2);
    assert!(recorder.unsettled().is_some());
    write_bases(&mut recorder);
    let mark = Mark {
        revision: 2,
        hash: "hash".into(),
    };
    recorder.saving(&moment(2), mark.clone(), NOW);
    recorder.saved(&moment(2), mark.clone(), NOW);
    assert_eq!(recorder.trouble(), None);
    let past = past(&folder);
    assert_eq!(past.parts.len(), 1);
    for x in 0..=2 {
        assert_eq!(past.version(x.into()), Ok(at(x)));
    }
    assert_eq!(past.head().unwrap().marks.saved, Some(mark));
}

#[test]
fn the_next_day_starts_another_part() {
    let folder = tempdir().unwrap();
    let mut recorder = recorder(&folder);
    change(&mut recorder, 1);
    let mark = Mark {
        revision: 1,
        hash: "hash".into(),
    };
    recorder.saved(&moment(1), mark.clone(), NOW);
    let tomorrow = Note {
        at: NOW + 86_400_000,
        ..note(2)
    };
    recorder.change(&at(1), &tomorrow, &Delta::between(&at(1), &at(2)));
    // The first part's whole version was written before the change was, and
    // this one can wait because the first part leads there.
    assert_eq!(recorder.bases.len(), 1);
    assert_eq!(past(&folder).version(2), Ok(at(2)));
    write_bases(&mut recorder);
    let past = past(&folder);
    assert_eq!(past.parts.len(), 2);
    assert_eq!(past.version(2), Ok(at(2)));
    // It knows what the file has, so a crash can be undone from it alone.
    assert_eq!(past.head().unwrap().marks.saved, Some(mark));
}

#[test]
fn work_goes_on_when_nothing_can_be_written() {
    let folder = tempdir().unwrap();
    let mut recorder = recorder(&folder);
    fs::write(recorder.folder(), "in the way").unwrap();
    change(&mut recorder, 1);
    change(&mut recorder, 2);
    assert!(recorder.trouble().is_some());
    recorder.mend(&moment(2), NOW);
    assert!(recorder.trouble().is_some());
    fs::remove_file(recorder.folder()).unwrap();
    // The first change that can be written brings everything before it along.
    change(&mut recorder, 3);
    assert_eq!(recorder.trouble(), None);
    write_bases(&mut recorder);
    assert_eq!(past(&folder).version(2), Ok(at(2)));
    assert_eq!(past(&folder).version(3), Ok(at(3)));
}

#[test]
fn it_mends_itself_without_another_change() {
    let folder = tempdir().unwrap();
    let mut recorder = recorder(&folder);
    fs::write(recorder.folder(), "in the way").unwrap();
    change(&mut recorder, 1);
    fs::remove_file(recorder.folder()).unwrap();
    recorder.mend(&moment(1), NOW);
    assert_eq!(recorder.trouble(), None);
    // Doing so again changes nothing.
    recorder.mend(&moment(1), NOW);
    write_bases(&mut recorder);
    assert_eq!(past(&folder).parts.len(), 1);
    assert_eq!(past(&folder).version(1), Ok(at(1)));
}

#[test]
fn a_whole_version_waits_until_it_can_be_written() {
    let folder = tempdir().unwrap();
    let mut recorder = recorder(&folder);
    change(&mut recorder, 1);
    let tomorrow = Note {
        at: NOW + 86_400_000,
        ..note(2)
    };
    recorder.change(&at(1), &tomorrow, &Delta::between(&at(1), &at(2)));
    let base = recorder.bases().pop().unwrap();
    recorder.keep_base(base, &io::Error::other("the disk is full"));
    assert_eq!(recorder.trouble(), Some("the disk is full"));
    // A line that can be written doesn't change that.
    change(&mut recorder, 3);
    assert_eq!(recorder.trouble(), Some("the disk is full"));
    write_bases(&mut recorder);
    assert_eq!(recorder.trouble(), None);
    assert!(past(&folder).parts[1].base.is_some());
}

#[test]
fn nothing_is_confirmed_without_a_whole_version_to_start_from() {
    let folder = tempdir().unwrap();
    let mut recorder = recorder(&folder);
    fs::create_dir(recorder.folder()).unwrap();
    let own = folder.path().join("design");
    close(&own, true);
    change(&mut recorder, 1);
    assert!(recorder.trouble().is_some());
    assert_eq!(past(&folder).parts, [], "nothing is left of it");
    close(&own, false);
    change(&mut recorder, 2);
    assert_eq!(recorder.trouble(), None);
    assert_eq!(past(&folder).version(1), Ok(at(1)));
    assert_eq!(past(&folder).version(2), Ok(at(2)));
}

#[test]
fn a_whole_version_is_there_before_the_log_that_needs_it() {
    let folder = tempdir().unwrap();
    change(&mut recorder(&folder), 1);
    let made = |file: &Option<PathBuf>| {
        let file = fs::metadata(file.as_ref().unwrap()).unwrap();
        file.created().unwrap()
    };
    let part = &past(&folder).parts[0];
    // Zoba may be stopped between the two.
    let [base, log] = [made(&part.base), made(&part.log)];
    // The clocks files have go in steps elsewhere, so both may be in the same one.
    assert!(base < log || cfg!(not(target_os = "macos")) && base == log);
}

#[test]
fn parts_stay_in_order_when_the_clock_is_set_back() {
    let folder = tempdir().unwrap();
    change(&mut recorder(&folder), 1);
    // Zoba is started again while the clock is a month ahead, and only saves.
    let mark = Mark {
        revision: 1,
        hash: "hash".into(),
    };
    let ahead = NOW + 31 * 86_400_000;
    recorder(&folder).saved(&moment(1), mark.clone(), ahead);
    // And once more when the clock is right again.
    let mut right = recorder(&folder);
    right.marks.saved(mark.clone());
    change(&mut right, 2);
    let head = past(&folder).head().unwrap();
    assert_eq!((head.revision, head.marks.saved), (2, Some(mark)));
    assert_eq!(past(&folder).version(2), Ok(at(2)));
    // It doesn't start another part for every change from then on.
    change(&mut right, 3);
    assert_eq!(past(&folder).parts.len(), 3);
    assert_eq!(past(&folder).version(3), Ok(at(3)));
}

#[test]
fn what_is_held_is_written_in_one_go() {
    let folder = tempdir().unwrap();
    let mut recorder = recorder(&folder);
    change(&mut recorder, 1);
    let log = past(&folder).parts[0].log.clone().unwrap();
    let lines = || fs::read_to_string(&log).unwrap().lines().count();
    let mark = Mark {
        revision: 2,
        hash: "theirs".into(),
    };
    recorder.hold();
    change(&mut recorder, 2);
    recorder.saved(&moment(2), mark, NOW);
    let tomorrow = Note {
        at: NOW + 86_400_000,
        ..note(3)
    };
    // Not even a new day comes between them.
    recorder.change(&at(2), &tomorrow, &Delta::between(&at(2), &at(3)));
    assert_eq!(lines(), 2);
    recorder.release();
    assert_eq!(lines(), 5);
    assert_eq!(past(&folder).version(3), Ok(at(3)));
    // Holding nothing writes nothing.
    recorder.hold();
    recorder.release();
    assert_eq!(lines(), 5);
}

#[test]
fn what_was_held_may_start_a_part() {
    let folder = tempdir().unwrap();
    let mut recorder = recorder(&folder);
    recorder.hold();
    change(&mut recorder, 1);
    change(&mut recorder, 2);
    assert_eq!(past(&folder).head().unwrap().revision, 0);
    recorder.release();
    assert_eq!(past(&folder).version(2), Ok(at(2)));
    assert_eq!(recorder.trouble(), None);
}

#[test]
fn two_parts_at_the_same_moment_have_two_names() {
    let folder = tempdir().unwrap();
    let mut one = recorder(&folder);
    change(&mut one, 1);
    let mut two = recorder(&folder);
    change(&mut two, 1);
    assert_eq!(past(&folder).parts.len(), 2);
}

#[test]
fn it_follows_its_folder() {
    let folder = tempdir().unwrap();
    let mut recorder = recorder(&folder);
    change(&mut recorder, 1);
    let new = folder.path().join("other");
    // Nothing is in the way of its folder getting another name.
    let part = recorder.writer.take().map(Writer::pause);
    fs::rename(recorder.folder(), &new).unwrap();
    recorder.moved(&new);
    let (name, at_first) = part.unwrap();
    recorder.writer = Some(Writer::resume(&new.join(name), at_first).unwrap());
    change(&mut recorder, 2);
    write_bases(&mut recorder);
    assert_eq!(recorder.folder(), new);
    assert_eq!(Past::of(&new).unwrap().version(2), Ok(at(2)));
}

#[test]
fn a_save_that_took_a_while_starts_no_part() {
    let folder = tempdir().unwrap();
    let mut recorder = recorder(&folder);
    change(&mut recorder, 1);
    change(&mut recorder, 2);
    // Version 1 was being saved while version 2 was made, and by the time
    // that was done it was midnight.
    let mark = Mark {
        revision: 1,
        hash: "hash".into(),
    };
    let tomorrow = NOW + 86_400_000;
    recorder.saving(&moment(2), mark.clone(), tomorrow);
    recorder.saved(&moment(2), mark, tomorrow);
    let next = Note {
        at: tomorrow,
        ..note(3)
    };
    recorder.change(&at(2), &next, &Delta::between(&at(2), &at(3)));
    write_bases(&mut recorder);
    let past = past(&folder);
    let from: Vec<u64> = past.parts.iter().map(|part| part.from).collect();
    assert_eq!(from, [0, 2]);
    for x in 0..=3 {
        assert_eq!(past.version(x.into()), Ok(at(x)));
    }
}
