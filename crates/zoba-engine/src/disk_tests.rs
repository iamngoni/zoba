//
//  Zoba
//  disk_tests.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for reading, replacing and following a design's file.

#[cfg(target_os = "macos")]
use std::process::Command;
#[cfg(unix)]
use std::{
    os::unix::fs::PermissionsExt,
    time::{Duration, SystemTime},
};

use tempfile::{TempDir, tempdir};

use super::*;
use crate::testing::close;

/// A folder with one file in it, that Zoba has read.
fn there() -> (TempDir, Disk) {
    let folder = tempdir().unwrap();
    let path = real(folder.path()).unwrap().join("one.zob");
    fs::write(&path, b"first").unwrap();
    let (disk, bytes) = Disk::read(&path).unwrap();
    assert_eq!(bytes, b"first");
    (folder, disk)
}

fn files(folder: &TempDir) -> Vec<String> {
    let mut all: Vec<String> = fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    all.sort();
    all
}

#[test]
fn replacing_leaves_one_whole_file() {
    let (folder, mut disk) = there();
    assert_eq!(disk.look(), Look::Same);
    disk.replace(b"second, and longer").unwrap();
    assert_eq!(fs::read(disk.path()).unwrap(), b"second, and longer");
    assert_eq!(disk.look(), Look::Same);
    assert_eq!(files(&folder), ["one.zob"]);
}

// Windows has other rights and tags. Those are in `windows_tests.rs`.
#[test]
#[cfg(unix)]
fn rights_tags_and_birthday_stay() {
    let (_folder, mut disk) = there();
    let path = disk.path().to_owned();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
    let made = SystemTime::now() - Duration::from_hours(24);
    system::set_created(&File::options().write(true).open(&path).unwrap(), made);
    let name = "user.com.codecraft.tag";
    rustix::fs::setxattr(&path, name, b"red", rustix::fs::XattrFlags::empty()).unwrap();
    let tag = || {
        let mut tag = [0; 8];
        let long = rustix::fs::getxattr(&path, name, &mut tag[..]).unwrap();
        tag[..long].to_vec()
    };
    let before = fs::metadata(&path).unwrap();
    disk.replace(b"second").unwrap();
    let after = fs::metadata(&path).unwrap();
    assert_eq!(after.permissions().mode() & 0o777, 0o600);
    // Nobody can say when a file was made on Linux.
    #[cfg(not(target_os = "linux"))]
    assert_eq!(after.created().unwrap(), before.created().unwrap());
    assert!(after.modified().unwrap() >= before.modified().unwrap());
    assert_eq!(tag(), b"red");
}

#[test]
fn notices_other_programs() {
    let (_folder, mut disk) = there();
    let path = disk.path().to_owned();
    // One that writes into the file.
    fs::write(&path, b"other").unwrap();
    assert_eq!(disk.look(), Look::Changed);
    let (again, bytes) = Disk::read(&path).unwrap();
    assert_eq!(bytes, b"other");
    disk = again;
    // One that puts another file in its place, as git does.
    fs::remove_file(&path).unwrap();
    fs::write(&path, b"other").unwrap();
    assert_eq!(disk.look(), Look::Changed);
}

#[test]
fn follows_a_file_that_moves() {
    let (folder, mut disk) = there();
    let old = disk.path().to_owned();
    let new = old.with_file_name("two.zob");
    fs::rename(&old, &new).unwrap();
    assert_eq!(disk.look(), Look::Moved(new.clone()));
    disk.follow(new.clone());
    assert_eq!(disk.look(), Look::Same);
    disk.replace(b"second").unwrap();
    assert_eq!(files(&folder), ["two.zob"]);
    // A folder around it can move too.
    let inside = old.with_file_name("folder");
    fs::create_dir(&inside).unwrap();
    fs::rename(&new, inside.join("two.zob")).unwrap();
    assert_eq!(disk.look(), Look::Moved(inside.join("two.zob")));
}

#[test]
fn knows_when_a_file_is_gone() {
    let (folder, mut disk) = there();
    let path = disk.path().to_owned();
    let trash = if cfg!(windows) {
        "$Recycle.Bin"
    } else {
        ".Trash"
    };
    let trash = path.with_file_name(trash);
    fs::create_dir(&trash).unwrap();
    fs::rename(&path, trash.join("one.zob")).unwrap();
    assert_eq!(disk.look(), Look::Gone, "in the Trash");
    fs::remove_file(trash.join("one.zob")).unwrap();
    assert_eq!(disk.look(), Look::Gone, "deleted");
    // Saving on purpose puts it back.
    disk.replace(b"back").unwrap();
    assert_eq!(fs::read(&path).unwrap(), b"back");
    assert_eq!(disk.look(), Look::Same);
    fs::remove_dir_all(folder.path()).unwrap();
    assert!(disk.replace(b"back").is_err());
}

#[test]
fn never_writes_over_a_file_when_making_one() {
    let (folder, disk) = there();
    let error = Disk::create(disk.path(), b"new").unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::AlreadyExists);
    assert_eq!(fs::read(disk.path()).unwrap(), b"first");
    let new = Disk::create(&disk.path().with_file_name("two.zob"), b"new").unwrap();
    assert_eq!(new.look(), Look::Same);
    assert_eq!(files(&folder), ["one.zob", "two.zob"]);
    assert!(new.is(new.path()) && !disk.is(new.path()));
}

#[test]
#[cfg(target_os = "macos")]
fn a_locked_file_is_left_alone() {
    let (folder, mut disk) = there();
    let lock = |flag: &str| {
        let done = Command::new("chflags").arg(flag).arg(disk.path()).status();
        assert!(done.unwrap().success());
    };
    lock("uchg");
    let path = disk.path().to_owned();
    let error = disk.replace(b"second").unwrap_err();
    assert_eq!(error.to_string(), "it is locked in Finder");
    assert_eq!(fs::read(&path).unwrap(), b"first");
    assert_eq!(files(&folder), ["one.zob"]);
    let done = Command::new("chflags").arg("nouchg").arg(&path).status();
    assert!(done.unwrap().success());
    disk.replace(b"second").unwrap();
}

#[test]
fn a_file_that_may_only_be_read_is_left_alone() {
    let (folder, mut disk) = there();
    let path = disk.path().to_owned();
    let lock = |is_locked: bool| {
        let mut rights = fs::metadata(&path).unwrap().permissions();
        rights.set_readonly(is_locked);
        fs::set_permissions(&path, rights).unwrap();
    };
    lock(true);
    let error = disk.replace(b"second").unwrap_err();
    assert_eq!(error.to_string(), "it may only be read");
    lock(false);
    // Nor is it written when that would leave half of it after a crash.
    close(folder.path(), true);
    let error = disk.replace(b"second").unwrap_err();
    let created = Disk::create(&path.with_file_name("two.zob"), b"new");
    close(folder.path(), false);
    assert_eq!(error.kind(), io::ErrorKind::PermissionDenied);
    assert_eq!(created.unwrap_err().kind(), io::ErrorKind::PermissionDenied);
    assert_eq!(fs::read(&path).unwrap(), b"first");
    assert_eq!(files(&folder), ["one.zob"]);
    disk.replace(b"second").unwrap();
}

#[test]
fn what_a_crash_left_is_swept_up() {
    let (folder, disk) = there();
    for name in [
        ".one.zob.0a1b2c3d.part",
        ".two.zob.0a1b2c3d.part",
        ".one.zob.notes",
        "one.zob.0a1b2c3d.part",
        ".one.zob.ours.part",
    ] {
        fs::write(folder.path().join(name), "").unwrap();
    }
    disk.sweep();
    let left = [
        ".one.zob.notes",
        ".one.zob.ours.part",
        ".two.zob.0a1b2c3d.part",
        "one.zob",
        "one.zob.0a1b2c3d.part",
    ];
    assert_eq!(files(&folder), left);
}

#[test]
fn reading_what_is_not_there_says_so() {
    let (_folder, disk) = there();
    let path = disk.path().with_file_name("none.zob");
    assert_eq!(
        Disk::read(&path).unwrap_err().kind(),
        io::ErrorKind::NotFound
    );
    // Writing a folder isn't possible either.
    assert!(Disk::read(disk.path().parent().unwrap()).is_err());
}

#[test]
fn a_file_being_written_is_read_when_it_is_whole() {
    let (_folder, disk) = there();
    let path = disk.path().to_owned();
    let writer = {
        let path = path.clone();
        thread::spawn(move || {
            for round in 0..200_u32 {
                let line = format!("{round:04}").repeat(5_000);
                let mut file = File::create(&path).unwrap();
                for part in line.as_bytes().chunks(4_000) {
                    file.write_all(part).unwrap();
                }
            }
        })
    };
    let mut whole = 0;
    while !writer.is_finished() {
        if let Ok((_, bytes)) = Disk::read(&path)
            && bytes.len() == 20_000
        {
            assert_eq!(bytes[..4], bytes[19_996..]);
            whole += 1;
        }
    }
    writer.join().unwrap();
    let (disk, bytes) = Disk::read(&path).unwrap();
    assert_eq!(bytes.len(), 20_000);
    assert_eq!(disk.look(), Look::Same);
    assert!(whole < 100_000);
}

#[test]
fn a_file_moves_to_where_there_is_none() {
    let (folder, disk) = there();
    let one = disk.path().to_owned();
    let two = one.with_file_name("two.zob");
    move_new(&one, &two).unwrap();
    assert_eq!(disk.look(), Look::Moved(two.clone()));
    assert_eq!(files(&folder), ["two.zob"]);
    fs::write(&one, b"another").unwrap();
    let taken = move_new(&two, &one).unwrap_err();
    assert_eq!(taken.kind(), io::ErrorKind::AlreadyExists);
    assert_eq!(fs::read(&one).unwrap(), b"another");
    assert_eq!(fs::read(&two).unwrap(), b"first");
    let gone = move_new(&one.with_file_name("gone"), &one.with_file_name("three"));
    assert_eq!(gone.unwrap_err().kind(), io::ErrorKind::NotFound);
}

/// This is how a file gets to another disk.
#[test]
fn a_copy_never_replaces_anything() {
    let (folder, disk) = there();
    let one = disk.path().to_owned();
    let two = one.with_file_name("two.zob");
    let hour = std::time::Duration::from_secs(3_600);
    let written = std::time::UNIX_EPOCH + hour;
    let file = OpenOptions::new().write(true).open(&one).unwrap();
    file.set_modified(written).unwrap();
    copy_new(&one, &two).unwrap();
    assert_eq!(fs::read(&two).unwrap(), b"first");
    assert_eq!(fs::metadata(&two).unwrap().modified().unwrap(), written);
    fs::write(&two, b"another").unwrap();
    let taken = copy_new(&one, &two).unwrap_err();
    assert_eq!(taken.kind(), io::ErrorKind::AlreadyExists);
    assert_eq!(fs::read(&two).unwrap(), b"another");
    // A folder can't be read, and nothing is left of the try.
    let three = one.with_file_name("three.zob");
    assert!(copy_new(folder.path(), &three).is_err());
    assert_eq!(files(&folder), ["one.zob", "two.zob"]);
}
