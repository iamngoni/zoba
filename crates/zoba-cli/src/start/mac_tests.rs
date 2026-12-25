//
//  Zoba
//  mac_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for finding the app.

use std::{
    os::unix::fs::PermissionsExt as _,
    thread,
    time::{Duration, Instant},
};

use tempfile::tempdir;

use super::*;

/// A program that writes down what it was asked, instead of doing it.
fn stand_in(folder: &Path, name: &str) -> PathBuf {
    let path = folder.join(name);
    fs::write(&path, format!("#!/bin/sh\necho \"{name} $@\"\n")).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    path
}

#[test]
fn the_app_is_the_one_this_belongs_to_or_one_that_is_installed() {
    let kept = tempdir().unwrap();
    let homes = [kept.path().join("home"), kept.path().join("mac")];
    let alone = Path::new("/usr/local/bin/zoba");
    assert_eq!(app(alone, &homes), None);
    let shared = homes[1].join("Applications/Zoba.app");
    fs::create_dir_all(&shared).unwrap();
    assert_eq!(app(alone, &homes), Some(shared));
    let own = homes[0].join("Applications/Zoba.app");
    fs::create_dir_all(&own).unwrap();
    assert_eq!(app(alone, &homes), Some(own));
    let inside = Path::new("/Volumes/New/Zoba.app/Contents/Resources/bin/zoba");
    let new = PathBuf::from("/Volumes/New/Zoba.app");
    assert_eq!(app(inside, &homes), Some(new));
}

#[test]
fn a_program_that_fails_says_why() {
    let mut works = Command::new("/usr/bin/true");
    finish(&mut works).unwrap();
    let mut fails = Command::new("/bin/ls");
    fails.arg("/nowhere/at/all");
    let why = finish(&mut fails).unwrap_err().to_string();
    assert!(why.contains("/nowhere/at/all"), "{why}");
}

#[test]
fn agents_get_the_app_out_of_the_way_and_people_in_front() {
    let kept = tempdir().unwrap();
    let log = kept.path().join("log");
    let opener = kept.path().join("open");
    let script = format!("#!/bin/sh\necho \"$@\" >> '{}'\n", log.display());
    fs::write(&opener, script).unwrap();
    fs::set_permissions(&opener, fs::Permissions::from_mode(0o755)).unwrap();
    let start = Start {
        program: stand_in(kept.path(), "zoba"),
        app: Some("/Applications/Zoba.app".into()),
        opener,
    };
    let places = Places::in_home(&kept.path().join("home"));
    start.behind(&places).unwrap();
    assert!(!places.data.exists(), "the app looks after its own things");
    let designs = ["/a/home.zob".into(), "/a/due.zob".into()];
    start.open(&designs).unwrap();
    assert_eq!(
        fs::read_to_string(log).unwrap(),
        "-g -j /Applications/Zoba.app --args --behind\n-a /Applications/Zoba.app /a/home.zob /a/due.zob\n"
    );
}

#[test]
fn without_the_app_one_without_a_window_does_the_work() {
    let kept = tempdir().unwrap();
    let start = Start::here().unwrap();
    assert!(start.program.is_file() && start.opener.is_file());
    let start = Start {
        program: stand_in(kept.path(), "zoba"),
        ..start.without_app()
    };
    let places = Places::in_home(&kept.path().join("home"));
    start.behind(&places).unwrap();
    let log = places.data.join("serve.log");
    let since = Instant::now();
    while fs::read_to_string(&log).unwrap() != "zoba serve --idle 10\n" {
        assert!(since.elapsed() < Duration::from_secs(20), "it never ran");
        thread::sleep(Duration::from_millis(5));
    }
    let why = start.open(&["/a/home.zob".into()]).unwrap_err();
    assert!(why.to_string().contains("isn't installed"), "{why}");
}
