//
//  Zoba
//  linux_tests.rs
//
//  Created by Ngonidzashe Mangudya on 26/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for where a file goes on Linux that is thrown away.

use std::{
    os::unix::fs::{PermissionsExt as _, symlink},
    slice,
};

use tempfile::{TempDir, tempdir, tempdir_in};

use super::*;

/// A folder that is on another disk than the usual ones, which is one in
/// memory. A machine may have none.
fn elsewhere() -> Option<TempDir> {
    let there = tempdir_in("/dev/shm").ok()?;
    let here = tempdir().unwrap();
    (disk_of(there.path()).ok()? != disk_of(here.path()).unwrap()).then_some(there)
}

fn place(there: There) -> (PathBuf, String) {
    let There::File { at, note } = there;
    let words = fs::read_to_string(note.unwrap()).unwrap();
    let path = words.lines().nth(1).unwrap().strip_prefix("Path=");
    (at, path.unwrap().to_owned())
}

#[test]
fn a_file_on_the_same_disk_goes_home() {
    let folder = tempdir().unwrap();
    let file = folder.path().join("one.zob");
    fs::write(&file, "one").unwrap();
    // It isn't there yet, and neither is what it is in.
    let home = folder.path().join("share/Trash");
    let (at, said) = place(throw_near(&file, &home, 0).unwrap());
    assert_eq!(at, home.join("files/one.zob"));
    assert_eq!(said, file.to_str().unwrap());
}

#[test]
fn a_disk_that_cannot_have_one_gets_its_files_copied_home() {
    let Some(other) = elsewhere() else { return };
    let folder = tempdir().unwrap();
    let file = other.path().join("one.zob");
    fs::write(&file, "one").unwrap();
    fs::set_permissions(&file, fs::Permissions::from_mode(0o640)).unwrap();
    let home = folder.path().join("Trash");
    // That is what is left when nothing else works.
    let there = folder::throw(&home, &file, &file, 0).unwrap();
    assert!(!file.exists());
    let (at, _) = place(there.clone());
    assert_eq!(fs::read_to_string(&at).unwrap(), "one");
    let mode = fs::metadata(&at).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o640);
    let thrown = super::super::Thrown { path: file, there };
    thrown.put_back().unwrap();
    assert_eq!(fs::read_to_string(&thrown.path).unwrap(), "one");
    assert!(!at.exists());
}

#[test]
fn another_disk_has_its_own() {
    let Some(other) = elsewhere() else { return };
    let folder = tempdir().unwrap();
    let file = other.path().join("one.zob");
    fs::write(&file, "one").unwrap();
    let home = folder.path().join("Trash");
    let there = throw_near(&file, &home, 0).unwrap();
    let (at, said) = place(there.clone());
    assert!(!home.exists(), "it is in {}", at.display());
    // The note says where it was on that disk, wherever that is tomorrow.
    let top = Path::new("/dev/shm");
    assert!(at.starts_with(top), "{}", at.display());
    assert_eq!(top.join(said), file);
    super::super::Thrown {
        path: file.clone(),
        there,
    }
    .put_back()
    .unwrap();
    assert!(file.is_file() && !at.exists());
}

#[test]
fn a_folder_that_others_could_have_put_there_is_not_used() {
    let folder = tempdir().unwrap();
    let top = folder.path();
    let user = rustix::process::getuid().as_raw();
    let own = top.join(format!(".Trash-{user}"));
    assert_eq!(on_disk(top), slice::from_ref(&own));
    // One for everybody counts when nobody can take away what others have.
    let shared = top.join(".Trash");
    fs::create_dir(&shared).unwrap();
    assert_eq!(on_disk(top), slice::from_ref(&own));
    fs::set_permissions(&shared, fs::Permissions::from_mode(0o1777)).unwrap();
    let theirs = shared.join(user.to_string());
    assert_eq!(on_disk(top), [theirs, own.clone()]);
    fs::remove_dir(&shared).unwrap();
    symlink(top, &shared).unwrap();
    assert_eq!(on_disk(top), slice::from_ref(&own));
    symlink(top, &own).unwrap();
    assert!(on_disk(top).is_empty());
    fs::remove_file(&own).unwrap();
    fs::create_dir(&own).unwrap();
    assert_eq!(on_disk(top), [own]);
}
