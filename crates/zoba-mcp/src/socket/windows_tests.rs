//
//  Zoba
//  windows_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for what the pipe is called.

use std::fs;

use tempfile::tempdir;

use super::*;

#[test]
fn every_folder_has_a_pipe_however_it_is_written() {
    let kept = tempdir().unwrap();
    let [own, other] = ["Own", "Other"].map(|name| kept.path().join(name));
    assert!(way_in(&own).is_err(), "it isn't there");
    for folder in [&own, &other] {
        fs::create_dir(folder).unwrap();
    }
    let path = way_in(&own).unwrap();
    let start = r"\\.\pipe\zoba-";
    assert!(path.to_string_lossy().starts_with(start), "{path:?}");
    let loud = own.to_string_lossy().to_uppercase();
    let odd = own.join(r"..\Own\");
    for same in [Path::new(&loud), &odd, &own.canonicalize().unwrap()] {
        assert_eq!(way_in(same).unwrap(), path, "{same:?}");
    }
    assert_ne!(way_in(&other).unwrap(), path);
}

#[test]
fn there_is_one_door_for_a_folder() {
    let kept = tempdir().unwrap();
    let path = way_in(kept.path()).unwrap();
    let door = open(&path).unwrap();
    let guest = Stream::connect(&path).unwrap();
    door.accept().unwrap();
    drop(guest);
    assert!(open(&path).is_err(), "somebody has it");
    clear(&path).unwrap();
    drop(door);
    drop(open(&path).unwrap());
}
