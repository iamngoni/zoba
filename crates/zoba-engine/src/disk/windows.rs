//
//  Zoba
//  windows.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What Windows knows about files.

use std::{
    fs::{self, File, FileTimes, Metadata, OpenOptions},
    io,
    os::windows::fs::{FileTimesExt as _, MetadataExt as _, OpenOptionsExt as _},
    path::{Path, PathBuf},
    thread,
    time::{Duration, SystemTime},
};

use zoba_windows::{Identity, dress_as, is_binned, plain, whereabouts};

pub(crate) use zoba_windows::{patiently, rename_new};

use super::Stamp;

pub(super) type Inode = Identity;

/// How far 1970 is from 1601, where Windows starts to count, in seconds.
const TO_1970: i64 = 11_644_473_600;

/// Enough to ask about a file. Nobody who has one for themselves is in the
/// way of that.
const ASK: u32 = 0x80;

/// Opens folders too.
const FOLDERS_TOO: u32 = 0x0200_0000;

/// How often Windows' clock for files goes on, at the least. What is written
/// twice in between has the same time.
const TICK: Duration = Duration::from_millis(16);

/// What tells whether a file has changed. One that was only just written gets
/// its own moment first, so that whoever writes it next does so at another.
pub(super) fn stamp_of(file: &File) -> io::Result<Stamp> {
    let mut meta = file.metadata()?;
    let age = meta.modified()?.elapsed().unwrap_or_default();
    let left = TICK.saturating_sub(age);
    if !left.is_zero() {
        thread::sleep(left);
        meta = file.metadata()?;
    }
    stamp(file, &meta)
}

fn stamp(file: &File, meta: &Metadata) -> io::Result<Stamp> {
    // Windows counts tenths of microseconds.
    let written = i64::try_from(meta.last_write_time()).unwrap_or(i64::MAX);
    Ok(Stamp {
        inode: Identity::of(file)?,
        size: meta.file_size(),
        modified: (written / 10_000_000 - TO_1970, written % 10_000_000 * 100),
    })
}

pub(super) fn stamp_at(path: &Path) -> io::Result<Stamp> {
    let mut asking = OpenOptions::new();
    let file = asking
        .access_mode(ASK)
        .custom_flags(FOLDERS_TOO)
        .open(path)?;
    stamp(&file, &file.metadata()?)
}

/// The path a file really has, whatever leads to it, written as people do.
///
/// # Errors
///
/// Says why it can't be told, such as when nothing is there.
pub fn real(path: &Path) -> io::Result<PathBuf> {
    fs::canonicalize(path).map(|path| plain(&path))
}

pub use zoba_windows::typed;

/// Where an open file is now.
pub(super) fn path_of(file: &File) -> Option<PathBuf> {
    whereabouts(file).ok()
}

/// Whether something is in the Recycle Bin.
pub(super) fn is_trashed(path: &Path) -> bool {
    is_binned(path)
}

/// Why a file isn't to be replaced, apart from its rights. Being read-only is
/// all there is here.
pub(super) const fn lock_on(_: &Path, _: &Metadata) -> Option<&'static str> {
    None
}

/// Copies who may do what with a file, and what programs have noted on it.
pub(super) fn copy_tags(from: &File, to: &File) -> io::Result<()> {
    dress_as(from, to)
}

/// Says when a file was made.
pub(super) fn set_created(file: &File, made: SystemTime) {
    let _ = file.set_times(FileTimes::new().set_created(made));
}

#[cfg(test)]
#[path = "windows_tests.rs"]
mod tests;
