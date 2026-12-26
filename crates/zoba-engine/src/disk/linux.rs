//
//  Zoba
//  linux.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What Linux knows about files.

use std::{
    ffi::OsStr,
    fs::{self, File, Metadata},
    io,
    os::{fd::AsRawFd as _, linux::fs::MetadataExt as _, unix::ffi::OsStrExt as _},
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

use rustix::{
    fs::{
        AtFlags, CWD, StatxAttributes, StatxFlags, XattrFlags, fgetxattr, flistxattr, fsetxattr,
        statx,
    },
    io::Errno,
};

use super::Stamp;

/// A disk, and a file on it.
pub(super) type Inode = (u64, u64);

/// How often the clock for files goes on, at the least. What is written twice
/// in between has the same time.
pub(super) const TICK: Duration = Duration::from_millis(10);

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
    fs::read_link(format!("/proc/self/fd/{}", file.as_raw_fd())).ok()
}

/// Whether something is in the Trash: the one in a home folder is
/// `Trash/files`, and other disks have a `.Trash-1000` or a `.Trash`.
pub(super) fn is_trashed(path: &Path) -> bool {
    let parts: Vec<&[u8]> = path.iter().map(OsStr::as_bytes).collect();
    parts.windows(2).any(|two| two == [&b"Trash"[..], b"files"])
        || parts.iter().any(|part| {
            let rest = part.strip_prefix(b".Trash");
            rest.is_some_and(|rest| rest.is_empty() || rest.starts_with(b"-"))
        })
}

/// Why a file isn't to be replaced, apart from its rights.
pub(super) fn lock_on(path: &Path, _: &Metadata) -> Option<&'static str> {
    let all = statx(CWD, path, AtFlags::empty(), StatxFlags::empty()).ok()?;
    let is_locked = all.stx_attributes.contains(StatxAttributes::IMMUTABLE);
    is_locked.then_some("it is locked with chattr")
}

/// Copies who may do what with a file, and the tags that people and programs
/// put on it.
pub(super) fn copy_tags(from: &File, to: &File) -> rustix::io::Result<()> {
    // The kernel holds no more than this, for all names and for each value.
    let mut names = vec![0; 1 << 16];
    let mut value = vec![0; 1 << 16];
    let long = flistxattr(from, &mut names[..])?;
    let names = names[..long].split(|own| *own == 0);
    let is_own = |name: &&[u8]| name.starts_with(b"user.") || *name == b"system.posix_acl_access";
    let mut all = Ok(());
    for name in names.filter(is_own) {
        let copied = fgetxattr(from, name, &mut value[..])
            .and_then(|long| fsetxattr(to, name, &value[..long], XattrFlags::empty()));
        match copied {
            // Somebody took it away in the meantime.
            Ok(()) | Err(Errno::NODATA) => {}
            Err(error) => all = Err(error),
        }
    }
    all
}

/// Nobody can say when a file was made on Linux.
pub(super) const fn set_created(_: &File, _: SystemTime) {}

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

#[cfg(test)]
#[path = "linux_tests.rs"]
mod tests;
