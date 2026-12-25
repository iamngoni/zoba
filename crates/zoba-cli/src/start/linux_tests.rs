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
    let script = format!(
        "#!/bin/sh\necho \"$@$ZOBA_TEST_SCREEN\" > '{}'\n",
        log.display()
    );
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
        screen: || Some(vec![("ZOBA_TEST_SCREEN".to_owned(), "1".to_owned())]),
    };
    let places = Places::in_home(&kept.path().join("home"));
    start.behind(&places).unwrap();
    wait_for(&log, "--behind1\n");
    assert!(!places.data.exists(), "the app looks after its own things");
    start
        .open(&["/a/home.zob".into(), "/a/due.zob".into()])
        .unwrap();
    wait_for(&log, "/a/home.zob /a/due.zob1\n");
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

#[test]
fn an_image_is_the_app_and_the_command() {
    let kept = tempdir().unwrap();
    let (image, log) = stand_in(kept.path(), "Zoba.AppImage");
    let start = Start {
        screen: || Some(Screen::new()),
        ..Start::of(image)
    };
    let places = Places::in_home(&kept.path().join("home"));
    start.behind(&places).unwrap();
    wait_for(&log, "--behind\n");
    start.open(&["/a/home.zob".into()]).unwrap();
    wait_for(&log, "/a/home.zob\n");
    start.without_app().behind(&places).unwrap();
    wait_for(&log, "serve --idle 10\n");
}

#[test]
fn without_a_desktop_there_is_no_window() {
    let kept = tempdir().unwrap();
    let (app, _) = stand_in(kept.path(), APP);
    let program = kept.path().join("zoba");
    fs::write(&program, "#!/bin/sh\necho \"zoba $@\"\n").unwrap();
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
    let start = Start {
        program,
        app: Some(app),
        screen: || None,
    };
    let places = Places::in_home(&kept.path().join("home"));
    start.behind(&places).unwrap();
    wait_for(&places.data.join("serve.log"), "zoba serve --idle 10\n");
    assert!(start.open(&["/a/home.zob".into()]).is_err());
}

#[test]
fn the_system_knows_the_desktop() {
    let said = "HOME=/home/me\nDISPLAY=:0\nWAYLAND_DISPLAY=wayland-0\nXAUTHORITY=\nXDG_DATA_DIRS=$'a b'\nXDG_RUNTIME_DIR=/run/user/1000\n";
    let own = [
        ("DISPLAY", ":0"),
        ("WAYLAND_DISPLAY", "wayland-0"),
        ("XDG_RUNTIME_DIR", "/run/user/1000"),
    ]
    .map(|(name, own)| (name.to_owned(), own.to_owned()));
    assert_eq!(screen_in(said).unwrap(), own);
    assert_eq!(screen_in("HOME=/home/me\nXAUTHORITY=/a\n"), None);
    assert_eq!(screen_in(""), None);
}
