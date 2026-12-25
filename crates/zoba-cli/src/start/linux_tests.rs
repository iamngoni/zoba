//
//  Zoba
//  linux_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for finding and starting the app.

use std::{
    os::unix::fs::PermissionsExt as _,
    time::{Duration, Instant},
};

use tempfile::tempdir;

use super::*;

/// A program that writes down what it was asked, instead of doing it.
fn stand_in(folder: &Path, name: &str) -> (PathBuf, PathBuf) {
    let (path, log) = (folder.join(name), folder.join(format!("{name}.log")));
    let script = format!("#!/bin/sh\necho \"$@\" > '{}'\n", log.display());
    fs::write(&path, script).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    (path, log)
}

fn wait_for(log: &Path, words: &str) {
    let since = Instant::now();
    while fs::read_to_string(log).unwrap_or_default() != words {
        assert!(since.elapsed() < Duration::from_secs(20), "{log:?}");
        thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn the_app_is_the_one_beside_this_or_one_that_is_installed() {
    let kept = tempdir().unwrap();
    let [own, other] = ["own", "other"].map(|name| kept.path().join(name));
    for folder in [&own, &other] {
        fs::create_dir(folder).unwrap();
    }
    let program = own.join("zoba");
    let folders = [kept.path().join("none"), other.clone()];
    assert_eq!(app(&program, &folders), None);
    let (installed, _) = stand_in(&other, APP);
    assert_eq!(app(&program, &folders), Some(installed));
    let (beside, _) = stand_in(&own, APP);
    assert_eq!(app(&program, &folders), Some(beside));
}

#[test]
fn agents_get_the_app_out_of_the_way_and_people_in_front() {
    let kept = tempdir().unwrap();
    let (app, log) = stand_in(kept.path(), APP);
    let start = Start {
        program: kept.path().join("zoba"),
        app: Some(app),
    };
    let places = Places::in_home(&kept.path().join("home"));
    start.behind(&places).unwrap();
    wait_for(&log, "--behind\n");
    assert!(!places.data.exists(), "the app looks after its own things");
    start
        .open(&["/a/home.zob".into(), "/a/due.zob".into()])
        .unwrap();
    wait_for(&log, "/a/home.zob /a/due.zob\n");
}

#[test]
fn without_the_app_one_without_a_window_does_the_work() {
    let kept = tempdir().unwrap();
    let start = Start::here().unwrap();
    assert!(start.program.is_file());
    let program = kept.path().join("zoba");
    fs::write(&program, "#!/bin/sh\necho \"zoba $@\"\n").unwrap();
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
    let start = Start {
        program,
        ..start.without_app()
    };
    let places = Places::in_home(&kept.path().join("home"));
    start.behind(&places).unwrap();
    wait_for(&places.data.join("serve.log"), "zoba serve --idle 10\n");
    let why = start.open(&["/a/home.zob".into()]).unwrap_err();
    assert!(why.to_string().contains("isn't installed"), "{why}");
}
