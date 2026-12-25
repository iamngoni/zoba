//
//  Zoba
//  windows.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Starts and ends browsers on Windows, which Zoba can't do yet.

use std::{
    io,
    path::Path,
    process::{Child, ChildStdin, ChildStdout},
};

/// A browser and its helpers.
pub(super) type Id = u32;

/// Starts it.
pub(super) fn spawn(_: &Path, _: &Path) -> io::Result<(Child, ChildStdin, ChildStdout)> {
    Err(io::Error::other(
        "Zoba can't start a browser on Windows yet",
    ))
}

/// The group that a browser and its helpers are in.
pub(super) const fn group_of(_: &Child) -> Option<Id> {
    None
}

/// Ends all of them at once.
pub(super) const fn end(_: Id) {}
