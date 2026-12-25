//
//  Zoba
//  aside_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use super::*;

fn names(folder: &Path) -> Vec<String> {
    let all = fs::read_dir(folder).unwrap();
    let mut names: Vec<_> = all
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

#[test]
fn a_file_that_was_put_aside_comes_back() {
    let folder = tempfile::tempdir().unwrap();
    let own = folder.path().join("zoba.exe");
    fs::write(&own, "old").unwrap();
    let mut aside = Aside::default();
    let there = aside.put(&own).unwrap();
    assert_eq!(names(folder.path()), ["zoba.exe.1.old"]);
    assert_eq!(fs::read_to_string(there).unwrap(), "old");
    fs::write(&own, "new").unwrap();
    aside.back();
    assert_eq!(names(folder.path()), ["zoba.exe"]);
    assert_eq!(fs::read_to_string(&own).unwrap(), "old");
}

#[test]
fn several_can_be_aside_until_they_are_tidied_away() {
    let folder = tempfile::tempdir().unwrap();
    let own = folder.path().join("zoba.exe");
    for text in ["first", "second", "third"] {
        fs::write(&own, text).unwrap();
        Aside::default().put(&own).unwrap();
    }
    // These are somebody's own.
    for name in ["notes.old", "zoba.exe", "a.b.old", "1.old"] {
        fs::write(folder.path().join(name), "").unwrap();
    }
    assert_eq!(names(folder.path()).len(), 7);
    Aside::tidy(folder.path());
    assert_eq!(
        names(folder.path()),
        ["1.old", "a.b.old", "notes.old", "zoba.exe"]
    );
    Aside::tidy(&folder.path().join("nowhere"));
}

#[test]
fn what_isnt_there_cant_be_put_aside() {
    let folder = tempfile::tempdir().unwrap();
    let mut aside = Aside::default();
    aside.put(&folder.path().join("zoba.exe")).unwrap_err();
    aside.back();
    assert!(names(folder.path()).is_empty());
}

/// A program that runs goes on under its other name, and only goes when it has
/// ended.
#[cfg(windows)]
#[test]
fn a_program_that_runs_can_be_put_aside() {
    use std::process::{Command, Stdio};
    let folder = tempfile::tempdir().unwrap();
    let own = folder.path().join("zoba.exe");
    let system = std::env::var_os("SystemRoot").unwrap();
    // It waits until what it is told ends.
    fs::copy(Path::new(&system).join("System32\\sort.exe"), &own).unwrap();
    let mut running = Command::new(&own)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .spawn()
        .unwrap();
    fs::write(&own, "new").unwrap_err();
    Aside::default().put(&own).unwrap();
    fs::write(&own, "new").unwrap();
    Aside::tidy(folder.path());
    assert_eq!(names(folder.path()), ["zoba.exe", "zoba.exe.1.old"]);
    drop(running.stdin.take());
    running.wait().unwrap();
    Aside::tidy(folder.path());
    assert_eq!(names(folder.path()), ["zoba.exe"]);
}
