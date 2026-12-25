//
//  Zoba
//  testing_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for what other tests lean on.

use std::{fs::File, process};

use super::*;

#[test]
fn a_script_gets_what_it_is_told() {
    let kept = tempfile::tempdir().unwrap();
    let own = program(
        kept.path(),
        "says",
        "#!/bin/sh\nprintf '%s|' \"$@\"\nexit 3\n",
    );
    let done = Command::new(own)
        .args(["one two", "--", "$x"])
        .output()
        .unwrap();
    assert_eq!(String::from_utf8_lossy(&done.stdout), "one two|--|$x|");
    assert_eq!(done.status.code(), Some(3));
    assert_eq!(in_script(Path::new(r"C:\a b\c")), "C:/a b/c");
}

#[test]
fn it_is_known_who_has_a_file() {
    let kept = tempfile::tempdir().unwrap();
    let path = kept.path().join("own");
    fs::write(&path, "").unwrap();
    assert_eq!(users_of(&path), []);
    let _open = File::open(&path).unwrap();
    assert_eq!(users_of(&path), [process::id()]);
}

#[test]
fn a_program_is_there_until_it_is_ended() {
    let mut slow = Command::new("ping")
        .args(["-n", "30", "127.0.0.1"])
        .spawn()
        .unwrap();
    let number = slow.id().to_string();
    assert!(is_running(&number));
    kill(&number);
    slow.wait().unwrap();
    drop(slow);
    assert!(!is_running(&number));
}
