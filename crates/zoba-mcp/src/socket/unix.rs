//
//  Zoba
//  unix.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Unix sockets, on a Mac and on Linux.

use std::{
    fs, io,
    os::unix::fs::{DirBuilderExt as _, MetadataExt as _, PermissionsExt as _},
    path::{Path, PathBuf},
};

pub(crate) use std::os::unix::net::{UnixListener as Listener, UnixStream as Stream};

use super::short;

/// How long the way to a socket can be. The system has room for 104 bytes,
/// and the last is a zero.
const LONGEST: usize = 103;

/// Opens a socket that only this user can come through. Nothing may be there.
pub(crate) fn open(path: &Path) -> io::Result<Listener> {
    let listener = Listener::bind(path)?;
    // Nobody else who uses this computer has any business here.
    fs::set_permissions(path, fs::Permissions::from_mode(0o600))?;
    Ok(listener)
}

/// Takes away a socket that was left there, if there is one.
pub(crate) fn clear(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

/// Where the socket is that agents come in through, for the Zoba that keeps
/// its things in this folder.
pub(crate) fn way_in(data: &Path) -> io::Result<PathBuf> {
    let path = data.join("agents.sock");
    if path.as_os_str().len() <= LONGEST {
        return Ok(path);
    }
    // Where that is too long, a short way stands for it.
    let own = fs::metadata(data)?.uid();
    let folder = PathBuf::from(format!("/tmp/zoba-{own}"));
    private(&folder, own)?;
    let name = short(data.as_os_str().as_encoded_bytes());
    Ok(folder.join(format!("{name:016x}.sock")))
}

/// Makes a folder that only this user can use. Where anybody can make one,
/// one that is there already may be somebody else's.
fn private(folder: &Path, own: u32) -> io::Result<()> {
    let _ = fs::DirBuilder::new().mode(0o700).create(folder);
    let meta = fs::symlink_metadata(folder)?;
    let others_can = meta.mode() & 0o077;
    if meta.is_dir() && meta.uid() == own && others_can == 0 {
        return Ok(());
    }
    let what = format!("{} isn't a folder only you can use", folder.display());
    Err(io::Error::new(io::ErrorKind::PermissionDenied, what))
}

#[cfg(test)]
#[path = "unix_tests.rs"]
mod tests;
