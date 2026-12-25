//
//  Zoba
//  windows.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What stands for a socket on Windows. Zoba can't let agents in there yet.

use std::{
    io::{self, Read, Write},
    net::Shutdown,
    path::{Path, PathBuf},
    time::Duration,
};

/// Waits for agents' sides.
#[derive(Debug)]
pub(crate) struct Listener(());

/// One side of a connection.
#[derive(Debug)]
pub(crate) struct Stream(());

fn not_yet<T>() -> io::Result<T> {
    let why = "agents can't reach Zoba on Windows yet";
    Err(io::Error::new(io::ErrorKind::Unsupported, why))
}

impl Listener {
    pub(crate) fn accept(&self) -> io::Result<(Stream, ())> {
        not_yet()
    }
}

impl Stream {
    pub(crate) fn connect(_: impl AsRef<Path>) -> io::Result<Self> {
        not_yet()
    }

    pub(crate) fn try_clone(&self) -> io::Result<Self> {
        not_yet()
    }

    pub(crate) fn set_read_timeout(&self, _: Option<Duration>) -> io::Result<()> {
        not_yet()
    }

    pub(crate) fn shutdown(&self, _: Shutdown) -> io::Result<()> {
        not_yet()
    }
}

impl Read for Stream {
    fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
        not_yet()
    }
}

impl Write for Stream {
    fn write(&mut self, _: &[u8]) -> io::Result<usize> {
        not_yet()
    }

    fn flush(&mut self) -> io::Result<()> {
        not_yet()
    }
}

/// Opens a way in that only this user can come through.
pub(crate) fn open(_: &Path) -> io::Result<Listener> {
    not_yet()
}

/// Where agents come in, for the Zoba that keeps its things in this folder.
#[expect(clippy::unnecessary_wraps, reason = "there may be none elsewhere")]
pub(crate) fn way_in(data: &Path) -> io::Result<PathBuf> {
    Ok(data.join("agents.sock"))
}
