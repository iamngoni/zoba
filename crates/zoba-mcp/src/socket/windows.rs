//
//  Zoba
//  windows.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! The pipe agents come in through on Windows.

use std::{
    io,
    path::{Path, PathBuf},
};

use zoba_windows::pipe::{self, Line};

use super::short;

pub(crate) use zoba_windows::pipe::Line as Stream;

/// Waits for agents' sides.
#[derive(Debug)]
pub(crate) struct Listener(pipe::Listener);

impl Listener {
    pub(crate) fn accept(&self) -> io::Result<(Line, ())> {
        Ok((self.0.accept()?, ()))
    }
}

/// Opens a pipe that only this user can come through. Nothing may be there.
pub(crate) fn open(path: &Path) -> io::Result<Listener> {
    pipe::Listener::bind(path).map(Listener)
}

/// There is nothing to take away: a pipe is gone with whoever made it.
#[expect(clippy::unnecessary_wraps, reason = "a socket may be in the way")]
pub(crate) const fn clear(_: &Path) -> io::Result<()> {
    Ok(())
}

/// Where the pipe is that agents come in through, for the Zoba that keeps its
/// things in this folder. Pipes have a place of their own, so the folder only
/// says what this one is called.
pub(crate) fn way_in(data: &Path) -> io::Result<PathBuf> {
    // However it is written, it is the same folder.
    let own = zoba_windows::plain(&data.canonicalize()?);
    let name = own.to_string_lossy().to_lowercase();
    Ok(pipe::named(short(name.as_bytes())))
}

#[cfg(test)]
#[path = "windows_tests.rs"]
mod tests;
