//
//  Zoba
//  start_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for finding the app.

use tempfile::tempdir;

use super::*;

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
