//
//  Zoba
//  browser_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for starting and ending the browser.

use super::*;
use crate::testing::browser;

#[test]
fn it_starts_with_the_first_page_and_ends_after_the_last() {
    let folder = tempfile::tempdir().unwrap();
    let browser = Browser::new(folder.path().join("profile"));
    assert!(browser.name().is_some(), "these tests need Chrome");
    assert!(!browser.is_running());
    let page = browser.open(Screen::default()).unwrap();
    let other = browser.open(Screen::default()).unwrap();
    assert!(browser.is_running());
    drop(other);
    // With a page left it stays.
    browser.rest();
    assert!(browser.is_running());
    assert_eq!(page.run("1 + 1").unwrap(), 2);
    drop(page);
    browser.rest();
    assert!(!browser.is_running());
    let page = browser.open(Screen::default()).unwrap();
    assert_eq!(page.run("2 + 2").unwrap(), 4);
}

#[test]
fn it_ends_by_itself_when_nobody_wants_a_page_for_a_while() {
    let folder = tempfile::tempdir().unwrap();
    let stays = Duration::from_millis(400);
    let browser = Browser::staying(find::folders(), folder.path().to_owned(), stays);
    let page = browser.open(Screen::default()).unwrap();
    // As long as somebody has one it stays, whatever happens on it.
    thread::sleep(stays * 2);
    assert_eq!(page.run("1 + 1").unwrap(), 2);
    drop(page);
    // Whoever comes soon finds it as it was.
    let agent = Arc::downgrade(&browser.running().unwrap());
    let page = browser.open(Screen::default()).unwrap();
    assert!(Weak::ptr_eq(
        &agent,
        &Arc::downgrade(&browser.running().unwrap())
    ));
    let start = Instant::now();
    drop(page);
    while browser.is_running() && start.elapsed() < TO_START {
        thread::sleep(Duration::from_millis(5));
    }
    assert!(start.elapsed() >= stays && start.elapsed() < TO_START);
    // And whoever comes late starts it again.
    let page = browser.open(Screen::default()).unwrap();
    assert_eq!(page.run("2 + 2").unwrap(), 4);
}

#[test]
fn pages_hear_when_it_ends_and_the_next_one_starts_it_again() {
    let folder = tempfile::tempdir().unwrap();
    let browser = Browser::new(folder.path().to_owned());
    let page = browser.open(Screen::default()).unwrap();
    let running = browser.running().unwrap();
    running.group.end();
    let start = Instant::now();
    while !page.is_gone() && start.elapsed() < TO_START {
        thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(page.run("1"), Err(CantBrowse::Gone));
    assert!(!browser.is_running());
    let page = browser.open(Screen::default()).unwrap();
    assert_eq!(page.run("1").unwrap(), 1);
}

#[test]
fn it_starts_when_another_zoba_has_just_let_go_of_its_profile() {
    let folder = tempfile::tempdir().unwrap();
    let [last, next] = [(); 2].map(|()| Browser::new(folder.path().to_owned()));
    let page = last.open(Screen::default()).unwrap();
    thread::scope(|scope| {
        scope.spawn(move || {
            thread::sleep(Duration::from_millis(500));
            drop(page);
            last.rest();
        });
        let page = next.open(Screen::default()).unwrap();
        assert_eq!(page.run("1 + 1").unwrap(), 2);
    });
}

#[cfg(unix)]
#[test]
fn it_starts_where_one_was_killed_while_the_computer_had_another_name() {
    let folder = tempfile::tempdir().unwrap();
    let lock = folder.path().join("SingletonLock");
    std::os::unix::fs::symlink("another-computer-4242", lock).unwrap();
    let browser = Browser::new(folder.path().to_owned());
    let page = browser.open(Screen::default()).unwrap();
    assert_eq!(page.run("1 + 1").unwrap(), 2);
}

#[cfg(unix)]
#[test]
fn one_that_sees_few_files_has_a_place_for_those_it_needs() {
    let here = tempfile::tempdir().unwrap();
    let programs = here.path().join("programs");
    let own = |profile: &str| Browser::among(vec![programs.clone()], here.path().join(profile));
    // Others can have them anywhere.
    assert_eq!(own("Web").folder(), env::temp_dir());
    let program = programs.join(find::place_of("Chromium").unwrap());
    fs::create_dir_all(program.parent().unwrap()).unwrap();
    fs::write(here.path().join("snap"), "").unwrap();
    std::os::unix::fs::symlink(here.path().join("snap"), &program).unwrap();
    let folder = own("Web").folder();
    let name = program.file_name().unwrap();
    let common = env::home_dir().unwrap().join("snap").join(name);
    assert!(folder.starts_with(common.join("common/zoba")), "{folder:?}");
    // Nobody shares it with somebody who has another profile.
    assert_ne!(own("Other").folder(), folder);
    let long = "a long name ".repeat(40);
    let name = own(&long).folder();
    let name = name.parent().unwrap().file_name().unwrap();
    assert!(name.len() <= LONG, "{name:?}");
}

/// Puts a program there that does what a script says.
#[cfg(unix)]
fn put_script(program: &Path, does: &str) {
    use std::os::unix::fs::PermissionsExt as _;
    fs::write(program, format!("#!/bin/sh\n{does}\n")).unwrap();
    fs::set_permissions(program, fs::Permissions::from_mode(0o755)).unwrap();
}

/// Puts a program there that ends at once.
#[cfg(unix)]
fn put_no_browser(program: &Path) {
    put_script(program, "exit 0");
}

/// The same. Asked for nothing it knows, this one leaves.
#[cfg(windows)]
fn put_no_browser(program: &Path) {
    let root = std::env::var_os("SystemRoot").unwrap();
    let own = Path::new(&root).join(r"System32\whoami.exe");
    fs::copy(own, program).unwrap();
}

#[test]
fn it_says_why_it_cant_start() {
    let folder = tempfile::tempdir().unwrap();
    let programs = folder.path().join("programs");
    let own = Browser::among(vec![programs.clone()], folder.path().join("profile"));
    assert_eq!(own.name(), None);
    assert_eq!(own.open(Screen::default()), Err(CantBrowse::Nobody));
    // One that isn't a browser at all.
    let program = programs.join(find::place_of("Chromium").unwrap());
    fs::create_dir_all(program.parent().unwrap()).unwrap();
    put_no_browser(&program);
    let why = || own.open(Screen::default()).unwrap_err().to_string();
    assert_eq!(why(), "Chromium can't be started: it ended at once");
    // One that says what it needs.
    #[cfg(unix)]
    {
        let says = "[1:1:1226/010203.4:FATAL:own/host.cc:5] It has no sandbox. There is none.";
        put_script(&program, &format!("echo '{says}' >&2\nexit 1"));
        let needs = "Chromium can't be started: It has no sandbox. There is none";
        assert_eq!(why(), needs);
    }
}

#[test]
fn it_is_what_the_user_has() {
    let page = browser().open(Screen::default()).unwrap();
    let agent = page.run("navigator.userAgent").unwrap();
    let agent = agent.as_str().unwrap();
    assert!(
        agent.contains("Chrome/") && !agent.contains("Headless"),
        "{agent}"
    );
}
