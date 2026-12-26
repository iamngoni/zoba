//
//  Zoba
//  unix_tests.rs
//
//  Created by Ngonidzashe Mangudya on 26/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for giving files other names on a Mac and Linux.

use std::path::PathBuf;

use tempfile::{TempDir, tempdir};

use super::*;

fn there() -> (TempDir, PathBuf, PathBuf) {
    let folder = tempdir().unwrap();
    let [one, two] = ["one", "two"].map(|name| folder.path().join(name));
    fs::write(&one, "one").unwrap();
    (folder, one, two)
}

/// Both ways to do it: at once, and on a disk that can't.
const WAYS: [fn(&Path, &Path) -> io::Result<()>; 2] = [rename_new, look_and_rename];

#[test]
fn a_file_is_renamed_unless_there_is_another() {
    for rename in WAYS {
        let (_folder, one, two) = there();
        rename(&one, &two).unwrap();
        assert_eq!(fs::read(&two).unwrap(), b"one");
        assert!(!one.exists());
        fs::write(&one, "new").unwrap();
        let taken = rename(&one, &two).unwrap_err();
        assert_eq!(taken.kind(), io::ErrorKind::AlreadyExists);
        assert_eq!(fs::read(&one).unwrap(), b"new");
        assert_eq!(fs::read(&two).unwrap(), b"one");
        // A link that leads nowhere is something too.
        fs::remove_file(&two).unwrap();
        std::os::unix::fs::symlink("nowhere", &two).unwrap();
        let taken = rename(&one, &two).unwrap_err();
        assert_eq!(taken.kind(), io::ErrorKind::AlreadyExists);
        let gone = rename(&two.with_file_name("three"), &one.with_file_name("four"));
        assert_eq!(gone.unwrap_err().kind(), io::ErrorKind::NotFound);
    }
}

#[test]
fn only_its_capitals_can_change() {
    for rename in WAYS {
        let (folder, one, _) = there();
        let large = folder.path().join("One");
        rename(&one, &large).unwrap();
        let mut all = fs::read_dir(folder.path()).unwrap().flatten();
        assert_eq!(all.next().unwrap().file_name(), "One");
        assert!(all.next().is_none());
    }
}

#[test]
fn a_second_name_of_the_same_file_is_another() {
    for rename in WAYS {
        let (_folder, one, two) = there();
        fs::hard_link(&one, &two).unwrap();
        assert!(!is_one(&one, &two));
        let taken = rename(&one, &two).unwrap_err();
        assert_eq!(taken.kind(), io::ErrorKind::AlreadyExists);
        assert!(one.exists() && two.exists());
    }
}
