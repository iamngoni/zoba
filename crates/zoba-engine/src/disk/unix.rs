//
//  Zoba
//  unix.rs
//
//  Created by Ngonidzashe Mangudya on 26/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What a Mac and Linux do with files in the same way.

use std::{fs, io, os::unix::fs::MetadataExt as _, path::Path};

use rustix::{
    fs::{CWD, RenameFlags, renameat_with},
    io::Errno,
};

/// What disks say that can't promise to leave another file alone.
const CANNOT: [Errno; 4] = [Errno::INVAL, Errno::NOSYS, Errno::NOTSUP, Errno::OPNOTSUPP];

/// Gives a file another name or place on the same disk. Another file that is
/// there stays, and this one where it is.
pub(crate) fn rename_new(from: &Path, to: &Path) -> io::Result<()> {
    match renameat_with(CWD, from, CWD, to, RenameFlags::NOREPLACE) {
        Err(Errno::EXIST) if is_one(from, to) => fs::rename(from, to),
        Err(error) if CANNOT.contains(&error) => look_and_rename(from, to),
        done => done.map_err(Into::into),
    }
}

/// The same for a disk that can't do it in one step.
fn look_and_rename(from: &Path, to: &Path) -> io::Result<()> {
    if fs::symlink_metadata(to).is_ok() && !is_one(from, to) {
        return Err(io::ErrorKind::AlreadyExists.into());
    }
    fs::rename(from, to)
}

/// Whether two names lead to the same file, though it has only one. That is so
/// where "Home" and "home" are the same.
fn is_one(from: &Path, to: &Path) -> bool {
    let [from, to] = [from, to].map(fs::symlink_metadata);
    let (Ok(from), Ok(to)) = (from, to) else {
        return false;
    };
    from.nlink() == 1 && (from.dev(), from.ino()) == (to.dev(), to.ino())
}

#[cfg(test)]
#[path = "unix_tests.rs"]
mod tests;
