//
//  Zoba
//  windows_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for what is different about files on Windows.

use std::{thread, time::Duration};

use tempfile::tempdir;

use super::{super::*, *};

/// A design in a folder, and a way to say what has it for itself.
fn there(name: &str) -> (tempfile::TempDir, Disk) {
    let folder = tempdir().unwrap();
    let path = real(folder.path()).unwrap().join(name);
    let disk = Disk::create(&path, b"first").unwrap();
    (folder, disk)
}

#[test]
fn paths_are_written_as_people_do() {
    let (folder, disk) = there("one.zob");
    let path = real(&folder.path().join("ONE.ZOB")).unwrap();
    assert_eq!(path, disk.path());
    assert!(!path.to_string_lossy().contains('?'));
}

#[test]
fn a_file_is_dated_as_everywhere() {
    let (_folder, disk) = there("one.zob");
    let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH);
    let now = i64::try_from(now.unwrap().as_millis()).unwrap();
    assert!((now - disk.modified()).abs() < 60_000);
}

#[test]
fn a_file_in_the_bin_is_gone() {
    let (folder, disk) = there("one.zob");
    let bin = folder.path().join("$Recycle.Bin");
    fs::create_dir(&bin).unwrap();
    fs::rename(disk.path(), bin.join("$R1.zob")).unwrap();
    assert_eq!(disk.look(), Look::Gone);
}

#[test]
fn one_that_another_program_reads_can_be_replaced() {
    let (_folder, mut disk) = there("one.zob");
    // This is how most programs open what they read.
    let mut opening = OpenOptions::new();
    let held = opening.read(true).share_mode(1 | 2 | 4).open(disk.path());
    disk.replace(b"second").unwrap();
    assert_eq!(fs::read(disk.path()).unwrap(), b"second");
    drop(held.unwrap());
}

#[test]
fn one_that_another_program_has_for_itself_is_waited_for() {
    let (folder, mut disk) = there("one.zob");
    let hold = |path: &Path| OpenOptions::new().read(true).share_mode(0).open(path);
    // Zoba holds on to it too, so nobody can have it alone before that.
    let path = disk.path().to_owned();
    disk.handle = File::open(folder.path().join("..").join("none"))
        .unwrap_or_else(|_| File::open(std::env::current_exe().unwrap()).unwrap());
    let held = hold(&path).unwrap();
    thread::scope(|all| {
        all.spawn(move || {
            thread::sleep(Duration::from_millis(150));
            drop(held);
        });
        disk.replace(b"second").unwrap();
    });
    assert_eq!(fs::read(&path).unwrap(), b"second");
}

#[test]
fn notes_and_birthday_stay() {
    let (_folder, mut disk) = there("one.zob");
    let path = disk.path().to_owned();
    let made = SystemTime::now() - Duration::from_hours(24);
    set_created(&File::options().write(true).open(&path).unwrap(), made);
    let mut note = path.as_os_str().to_owned();
    note.push(":tag");
    fs::write(&note, "red").unwrap();
    let before = fs::metadata(&path).unwrap();
    disk.replace(b"second").unwrap();
    let after = fs::metadata(&path).unwrap();
    assert_eq!(after.created().unwrap(), before.created().unwrap());
    assert!(after.modified().unwrap() >= before.modified().unwrap());
    assert_eq!(fs::read(&note).unwrap(), b"red");
}

#[test]
fn deep_folders_are_no_trouble() {
    let folder = tempdir().unwrap();
    let mut deep = real(folder.path()).unwrap();
    for _ in 0..8 {
        deep.push("a folder with quite a long name, so that it adds up");
    }
    fs::create_dir_all(&deep).unwrap();
    let path = deep.join("one.zob");
    assert!(path.as_os_str().len() > 300);
    let mut disk = Disk::create(&path, b"first").unwrap();
    disk.replace(b"second").unwrap();
    assert_eq!(real(&path).unwrap(), path);
    let moved = deep.join("two.zob");
    fs::rename(&path, &moved).unwrap();
    assert_eq!(disk.look(), Look::Moved(moved));
}
