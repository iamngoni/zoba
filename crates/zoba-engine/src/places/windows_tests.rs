//
//  Zoba
//  windows_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for where things are on Windows.

use std::fs;

use super::*;

#[test]
fn copies_go_to_onedrive_when_it_is_there() {
    let home = tempfile::tempdir().unwrap();
    let home = home.path();
    let own = in_home(home);
    let data = home.join(r"AppData\Local\Zoba");
    assert_eq!(own.data, data);
    assert_eq!(own.web(), data.join(r"Cache\Web"));
    assert_eq!(own.designs, home.join(r"Documents\Zoba"));
    assert_eq!(own.backups, Some(data.join("Backups")));
    fs::create_dir(home.join("OneDrive")).unwrap();
    let backups = in_home(home).backups;
    assert_eq!(backups, Some(home.join(r"OneDrive\Zoba Backups")));
}

#[test]
fn windows_says_where_the_users_things_are() {
    let own = of_user().unwrap();
    let local = std::env::var_os("LOCALAPPDATA").unwrap();
    assert_eq!(own.data, Path::new(&local).join("Zoba"));
    assert!(own.designs.ends_with("Zoba") && own.designs.is_absolute());
    assert!(own.backups.unwrap().is_absolute());
}
