//
//  Zoba
//  unix_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for where the socket is, and who can use it.

use std::os::unix::fs::symlink;

use tempfile::tempdir;

use super::*;

#[test]
fn a_socket_is_beside_everything_else_unless_that_is_too_long() {
    let folder = Path::new("/Users/someone/Library/Application Support/Zoba");
    assert_eq!(way_in(folder).unwrap(), folder.join("agents.sock"));
    let kept = tempdir().unwrap();
    let long = kept.path().join("a".repeat(100));
    fs::create_dir(&long).unwrap();
    let path = way_in(&long).unwrap();
    assert!(path.as_os_str().len() <= LONGEST);
    assert_eq!(way_in(&long).unwrap(), path);
    let other = kept.path().join("b".repeat(100));
    fs::create_dir(&other).unwrap();
    assert_ne!(way_in(&other).unwrap(), path);
    // Nobody else can put a socket of theirs there.
    let own = path.parent().unwrap();
    let mode = fs::metadata(own).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o700);
    assert!(
        way_in(&kept.path().join("c".repeat(100))).is_err(),
        "it isn't there"
    );
}

#[test]
fn a_folder_others_can_use_is_not_trusted() {
    let kept = tempdir().unwrap();
    let own = fs::metadata(kept.path()).unwrap().uid();
    let at = |name: &str| kept.path().join(name);
    private(&at("new"), own).unwrap();
    private(&at("new"), own).unwrap();
    fs::set_permissions(at("new"), fs::Permissions::from_mode(0o770)).unwrap();
    assert!(private(&at("new"), own).is_err(), "others can use it");
    fs::write(at("file"), "").unwrap();
    assert!(private(&at("file"), own).is_err(), "it isn't a folder");
    fs::create_dir(at("mine")).unwrap();
    fs::set_permissions(at("mine"), fs::Permissions::from_mode(0o700)).unwrap();
    symlink(at("mine"), at("link")).unwrap();
    assert!(private(&at("link"), own).is_err(), "it leads elsewhere");
    let error = private(&at("mine"), own + 1).unwrap_err();
    assert!(
        error
            .to_string()
            .ends_with("mine isn't a folder only you can use")
    );
}
