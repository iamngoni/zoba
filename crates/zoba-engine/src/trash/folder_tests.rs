//
//  Zoba
//  folder_tests.rs
//
//  Created by Ngonidzashe Mangudya on 26/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for a folder with what was thrown away.

use std::path::PathBuf;

use proptest::prelude::*;
use tempfile::{TempDir, tempdir};
use zoba_file::testing::config;

use super::*;
use crate::testing::NOON;

/// A folder with a file in it, and one for what is thrown away.
fn there(name: &str) -> (TempDir, PathBuf, PathBuf) {
    let folder = tempdir().unwrap();
    let file = folder.path().join(name);
    fs::write(&file, name).unwrap();
    let trash = folder.path().join("Trash");
    (folder, file, trash)
}

fn thrown(trash: &Path, path: &Path) -> (PathBuf, PathBuf) {
    match throw(trash, path, path, NOON * 1000).unwrap() {
        There::File { at, note } => (at, note.unwrap()),
        #[cfg(windows)]
        other @ There::Binned(_) => panic!("{other:?}"),
    }
}

/// What an escaped path was.
fn unescaped(path: &str) -> Vec<u8> {
    let mut all = Vec::new();
    let mut rest = path.as_bytes();
    while let [own, after @ ..] = rest {
        rest = after;
        if *own == b'%' {
            let (code, after) = rest.split_at(2);
            let code = std::str::from_utf8(code).unwrap();
            all.push(u8::from_str_radix(code, 16).unwrap());
            rest = after;
        } else {
            all.push(*own);
        }
    }
    all
}

#[test]
fn a_note_says_where_a_file_was() {
    let (_folder, file, trash) = there("Café menu.zob");
    let (at, note) = thrown(&trash, &file);
    assert!(!file.exists());
    assert_eq!(at, trash.join("files/Café menu.zob"));
    assert_eq!(note, trash.join("info/Café menu.zob.trashinfo"));
    assert_eq!(fs::read_to_string(&at).unwrap(), "Café menu.zob");
    let words = fs::read_to_string(&note).unwrap();
    let lines: Vec<&str> = words.lines().collect();
    let [first, path, date] = lines[..] else {
        panic!("{words}");
    };
    assert_eq!(first, "[Trash Info]");
    let path = path.strip_prefix("Path=").unwrap();
    assert!(path.ends_with("/Caf%C3%A9%20menu.zob"), "{path}");
    assert_eq!(unescaped(path), file.as_os_str().as_encoded_bytes());
    // Noon somewhere, on that day or the next.
    let date = date.strip_prefix("DeletionDate=").unwrap();
    assert!(date.starts_with("2026-12-2") && date.len() == 19, "{date}");
    assert!(date.parse::<jiff::civil::DateTime>().is_ok(), "{date}");
}

#[cfg(unix)]
#[test]
fn nobody_else_can_look_into_it() {
    use std::os::unix::fs::PermissionsExt as _;
    let (_folder, file, trash) = there("one.zob");
    thrown(&trash, &file);
    for own in [&trash, &trash.join("files"), &trash.join("info")] {
        let mode = fs::metadata(own).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o700, "{}", own.display());
    }
}

#[test]
fn files_of_the_same_name_are_numbered() {
    let (_folder, file, trash) = there("one.zob");
    // One whose note is gone, and a note whose file is.
    fs::create_dir_all(trash.join("files")).unwrap();
    fs::create_dir_all(trash.join("info")).unwrap();
    fs::write(trash.join("files/one.zob"), "older").unwrap();
    fs::write(trash.join("info/one 2.zob.trashinfo"), "older").unwrap();
    let (at, note) = thrown(&trash, &file);
    assert_eq!(at, trash.join("files/one 3.zob"));
    assert_eq!(note, trash.join("info/one 3.zob.trashinfo"));
    assert_eq!(
        fs::read_to_string(trash.join("files/one.zob")).unwrap(),
        "older"
    );
    // Nothing is left of what didn't work.
    assert!(!trash.join("info/one.zob.trashinfo").exists());
    fs::write(&file, "again").unwrap();
    assert_eq!(thrown(&trash, &file).0, trash.join("files/one 4.zob"));
}

#[test]
fn a_file_stays_when_it_cannot_go() {
    let (folder, file, trash) = there("one.zob");
    // Something else is where the folder should be.
    fs::write(&trash, "").unwrap();
    assert!(throw(&trash, &file, &file, 0).is_err());
    assert!(file.is_file());
    fs::remove_file(&trash).unwrap();
    let gone = folder.path().join("gone.zob");
    let error = throw(&trash, &gone, &gone, 0).unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::NotFound);
    // And no note says that it did.
    assert_eq!(fs::read_dir(trash.join("info")).unwrap().count(), 0);
}

#[test]
fn long_names_leave_room_for_a_number() {
    let name = |stem: &str, number| numbered(Path::new(stem), number);
    assert_eq!(name("/a/one.zob", 1), "one.zob");
    assert_eq!(name("/a/one.zob", 12), "one 12.zob");
    assert_eq!(name("/a/one", 2), "one 2");
    let long = format!("/a/{}.zob", "é".repeat(125));
    assert_eq!(
        name(&long, 10_000),
        format!("{} 10000.zob", "é".repeat(100))
    );
}

proptest! {
    #![proptest_config(config(128))]

    #[test]
    fn a_path_comes_back_out_of_a_note(path in any::<String>()) {
        let own = escaped(Path::new(&path));
        prop_assert!(own.is_ascii() && !own.contains([' ', '\n', '=']));
        prop_assert_eq!(unescaped(&own), path.as_bytes());
    }
}
