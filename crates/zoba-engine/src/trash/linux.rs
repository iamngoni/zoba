//
//  Zoba
//  linux.rs
//
//  Created by Ngonidzashe Mangudya on 26/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Where desktops on Linux keep what was thrown away: in the home folder, and
//! on every other disk in a folder of its own.

use std::{
    fs, io,
    os::unix::fs::MetadataExt as _,
    path::{Path, PathBuf},
};

use super::{There, folder};
use crate::places::data_of_user;

/// Set on a folder in which nobody can take away what is somebody else's.
const STICKY: u32 = 0o1000;

pub(super) fn throw(path: &Path, now: i64) -> io::Result<There> {
    let home = data_of_user().ok_or_else(|| io::Error::other("you have no home folder"))?;
    throw_near(path, &home.join("Trash"), now)
}

/// Puts a file in the Trash at home, or in the one of the disk it is on. When
/// that disk can't have one, the file is copied home.
fn throw_near(path: &Path, home: &Path, now: i64) -> io::Result<There> {
    let disk = disk_of(path)?;
    // Nothing may have been thrown away here yet.
    let is_at_home = home.ancestors().find_map(|own| disk_of(own).ok()) == Some(disk);
    let is_on_it = |own: &&Path| disk_of(own).is_ok_and(|own| own == disk);
    let top = path.ancestors().skip(1).take_while(is_on_it).last();
    if let Some(top) = top.filter(|_| !is_at_home) {
        // Such a disk may be somewhere else tomorrow.
        let said = path.strip_prefix(top).unwrap_or(path);
        for trash in on_disk(top) {
            if let Ok(there) = folder::throw(&trash, path, said, now) {
                return Ok(there);
            }
        }
    }
    folder::throw(home, path, path, now)
}

fn disk_of(path: &Path) -> io::Result<u64> {
    fs::symlink_metadata(path).map(|own| own.dev())
}

/// Where this user's part of a disk's Trash can be. There may be a folder for
/// everybody, and otherwise each has their own.
fn on_disk(top: &Path) -> Vec<PathBuf> {
    let user = rustix::process::getuid().as_raw();
    let shared = top.join(".Trash");
    let is_safe =
        fs::symlink_metadata(&shared).is_ok_and(|own| own.is_dir() && own.mode() & STICKY != 0);
    let shared = is_safe.then(|| shared.join(user.to_string()));
    let own = top.join(format!(".Trash-{user}"));
    let mut all: Vec<PathBuf> = shared.into_iter().chain([own]).collect();
    // Somebody else could have put something there that leads elsewhere.
    all.retain(|own| {
        fs::symlink_metadata(own).map_or(true, |own| own.is_dir() && own.uid() == user)
    });
    all
}

#[cfg(test)]
#[path = "linux_tests.rs"]
mod tests;
