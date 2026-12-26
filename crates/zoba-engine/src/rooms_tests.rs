//
//  Zoba
//  rooms_tests.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for finding a design's history.

use tempfile::{TempDir, tempdir};
use zoba_doc::testing::id;

use super::*;

/// A folder with a file in it, and one for histories.
fn there() -> (TempDir, PathBuf, PathBuf) {
    let folder = tempdir().unwrap();
    let file = folder.path().join("one.zob");
    fs::write(&file, "").unwrap();
    let history = folder.path().join("History");
    (folder, file, history)
}

/// Makes the folder for a file, and marks it with a word.
fn mark(history: &Path, file: &Path, word: &str, opened: i64) -> PathBuf {
    let room = room(history, id("d3s1gn01"), file);
    let known = Known {
        path: file.to_owned(),
        name: word.into(),
        opened,
        is_left_out: false,
    };
    remember(&room, &known).unwrap();
    fs::write(room.join("word"), word).unwrap();
    room
}

fn word(room: &Path) -> Option<String> {
    fs::read_to_string(room.join("word")).ok()
}

#[test]
fn a_design_finds_its_folder_again() {
    let (_folder, file, history) = there();
    let made = mark(&history, &file, "one", 1);
    assert_eq!(room(&history, id("d3s1gn01"), &file), made);
    let other = room(&history, id("d3s1gn02"), &file);
    assert_ne!(other, made);
}

#[test]
fn a_copy_has_its_own_and_a_moved_file_keeps_it() {
    let (_folder, file, history) = there();
    mark(&history, &file, "one", 1);
    let copy = file.with_file_name("copy.zob");
    fs::copy(&file, &copy).unwrap();
    let copied = room(&history, id("d3s1gn01"), &copy);
    assert_eq!(word(&copied), None);
    let moved = file.with_file_name("two.zob");
    fs::rename(&file, &moved).unwrap();
    let kept = room(&history, id("d3s1gn01"), &moved);
    assert_eq!(word(&kept).as_deref(), Some("one"));
    assert_eq!(rooms(&history).len(), 1);
    // A folder that isn't there yet has nothing to follow with.
    let other = file.with_file_name("three.zob");
    let new = rename(&copied, id("d3s1gn01"), &other).unwrap();
    assert!(!new.exists() && new != copied);
}

#[test]
fn of_several_that_are_gone_the_latest_is_taken() {
    let (_folder, file, history) = there();
    for (name, opened) in [("a.zob", 2), ("b.zob", 3), ("c.zob", 1)] {
        let path = file.with_file_name(name);
        fs::write(&path, "").unwrap();
        mark(&history, &path, name, opened);
    }
    for name in ["a.zob", "b.zob", "c.zob"] {
        fs::remove_file(file.with_file_name(name)).unwrap();
    }
    let found = room(&history, id("d3s1gn01"), &file);
    assert_eq!(word(&found).as_deref(), Some("b.zob"));
}

#[test]
fn a_folder_follows_its_file() {
    let (_folder, file, history) = there();
    let one = mark(&history, &file, "one", 1);
    let own = id("d3s1gn01");
    assert_eq!(rename(&one, own, &file).unwrap(), one);
    let other = file.with_file_name("two.zob");
    fs::write(&other, "").unwrap();
    mark(&history, &other, "two", 2);
    // The file takes the place of another with the same ID, whose history
    // is put aside.
    fs::rename(&file, &other).unwrap();
    let now = rename(&one, own, &other).unwrap();
    assert_eq!(word(&now).as_deref(), Some("one"));
    assert_eq!(room(&history, own, &other), now);
    let mut words: Vec<_> = rooms(&history)
        .iter()
        .filter_map(|room| word(room))
        .collect();
    words.sort();
    assert_eq!(words, ["one", "two"]);
}

#[test]
fn recent_designs_are_the_ones_still_there() {
    let (_folder, file, history) = there();
    assert_eq!(recent(&history), []);
    let two = file.with_file_name("two.zob");
    let gone = file.with_file_name("gone.zob");
    for path in [&two, &gone] {
        fs::write(path, "").unwrap();
    }
    mark(&history, &file, "one", 1);
    mark(&history, &two, "two", 3);
    mark(&history, &gone, "gone", 2);
    fs::remove_file(&gone).unwrap();
    fs::create_dir(history.join("other")).unwrap();
    let names: Vec<Arc<str>> = recent(&history).into_iter().map(|one| one.name).collect();
    assert_eq!(names, ["two".into(), "one".into()]);
    let twice = history.join("d3s1gn01-another0");
    fs::create_dir(&twice).unwrap();
    let known = Known {
        path: file,
        name: "older".into(),
        opened: 0,
        is_left_out: false,
    };
    remember(&twice, &known).unwrap();
    assert_eq!(recent(&history).len(), 2);
}
