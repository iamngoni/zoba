//
//  Zoba
//  mac_tests.rs
//
//  Created by Ngonidzashe Mangudya on 26/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for keeping the browser out of the Dock.

use std::time::{Duration, Instant};

use super::*;
use crate::{Browser, Screen};

/// What macOS says about something, with its own tool.
fn asked(words: &[&str]) -> String {
    let said = Command::new("/usr/bin/lsappinfo").args(words).output();
    String::from_utf8_lossy(&said.unwrap().stdout).into_owned()
}

#[test]
fn it_has_said_that_it_has_no_window_before_it_becomes_the_browser() {
    let folder = tempfile::tempdir().unwrap();
    let browser = Browser::new(folder.path().to_owned());
    let _page = browser.open(Screen::default()).unwrap();
    let id = browser.running().unwrap().group.id.number();
    // This is what the Dock goes by: a program that was in the background when
    // it came, and has turned itself into another one since.
    let start = Instant::now();
    let known = loop {
        let own = asked(&["find", &format!("pid={id}")]);
        let known = asked(&["info", "-long", own.trim()]);
        if known.contains("LSCheckInTime") || start.elapsed() > Duration::from_secs(5) {
            break known;
        }
    };
    assert!(
        known.contains("\"LSApplicationHasReExecedItselfKey\"=true"),
        "{known}"
    );
    assert!(
        known.contains("\"ApplicationType\"=\"BackgroundOnly\""),
        "{known}"
    );
}

#[test]
fn it_starts_from_outside_the_app_it_is_a_part_of() {
    let folder = tempfile::tempdir().unwrap();
    let link = folder.path().join("Zoba");
    let words = |own: &Path| [own.as_os_str().to_owned(), BECOMES.into()];
    let this = env::current_exe().unwrap().canonicalize().unwrap();
    assert_eq!(before(folder.path()), words(&link));
    assert_eq!(fs::read_link(&link).unwrap(), this);
    // One that led to an older Zoba leads to this one.
    fs::remove_file(&link).unwrap();
    symlink("/nowhere", &link).unwrap();
    assert_eq!(before(folder.path()), words(&link));
    assert_eq!(fs::read_link(&link).unwrap(), this);
    // Without a place for it the browser starts all the same.
    assert_eq!(before(&folder.path().join("none")), Vec::<OsString>::new());
}
