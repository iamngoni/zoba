//
//  Zoba
//  mac.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What a Mac knows about files.

use std::{
    ffi::OsString,
    fs::{self, File, FileTimes, Metadata},
    io,
    os::{
        darwin::fs::FileTimesExt,
        macos::fs::MetadataExt,
        unix::ffi::{OsStrExt, OsStringExt},
    },
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

use rustix::fs::{CopyfileFlags, copyfile_state_alloc, copyfile_state_free, fcopyfile, getpath};

use super::Stamp;

/// A disk, and a file on it.
pub(super) type Inode = (u64, u64);

/// How often the clock for files goes on. Here it never stands still.
pub(super) const TICK: Duration = Duration::ZERO;

/// Set on a file that was locked in Finder.
const LOCKED: u32 = 0x2;

pub(super) fn stamp_of(file: &File) -> io::Result<Stamp> {
    file.metadata().map(|meta| stamp(&meta))
}

pub(super) fn stamp_at(path: &Path) -> io::Result<Stamp> {
    fs::metadata(path).map(|meta| stamp(&meta))
}

fn stamp(meta: &Metadata) -> Stamp {
    Stamp {
        inode: (meta.st_dev(), meta.st_ino()),
        size: meta.st_size(),
        modified: (meta.st_mtime(), meta.st_mtime_nsec()),
    }
}

/// Where an open file is now.
pub(super) fn path_of(file: &File) -> Option<PathBuf> {
    let path = getpath(file).ok()?.into_bytes();
    Some(PathBuf::from(OsString::from_vec(path)))
}

/// Whether something is in the Trash.
pub(super) fn is_trashed(path: &Path) -> bool {
    path.components()
        .any(|part| matches!(part.as_os_str().as_bytes(), b".Trash" | b".Trashes"))
}

/// Why a file isn't to be replaced, apart from its rights.
pub(super) fn lock_on(_: &Path, meta: &Metadata) -> Option<&'static str> {
    (meta.st_flags() & LOCKED != 0).then_some("it is locked in Finder")
}

/// Copies who may do what with a file, and Finder's tags on it.
pub(super) fn copy_tags(from: &File, to: &File) -> rustix::io::Result<()> {
    let state = copyfile_state_alloc()?;
    // SAFETY: both files are open for as long as this runs. The state was made
    // just now, and is freed once, after its last use.
    unsafe {
        let copied = fcopyfile(from, to, state, CopyfileFlags::ACL | CopyfileFlags::XATTR);
        copied.and(copyfile_state_free(state))
    }
}

/// Says when a file was made, if the disk can hold that.
pub(super) fn set_created(file: &File, made: SystemTime) {
    let _ = file.set_times(FileTimes::new().set_created(made));
}

/// The path a file really has, whatever leads to it.
///
/// # Errors
///
/// Says why it can't be told, such as when nothing is there.
pub fn real(path: &Path) -> io::Result<PathBuf> {
    fs::canonicalize(path)
}

/// The path that somebody wrote down.
#[must_use]
pub fn typed(path: &str) -> PathBuf {
    PathBuf::from(path)
}

/// Does something with a file. No other program can be in the way here.
pub(crate) fn patiently<T>(mut work: impl FnMut() -> io::Result<T>) -> io::Result<T> {
    work()
}
