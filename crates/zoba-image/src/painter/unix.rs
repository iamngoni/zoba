//
//  Zoba
//  unix.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Programs that end with everything they have started, on a Mac and on Linux.

use std::{
    fs, io,
    os::unix::process::CommandExt as _,
    path::{Path, PathBuf},
    process::{Child, Command},
};

use rustix::process::{Pid, Signal, kill_process_group};

/// The group of a program and what it starts.
pub(super) struct Family(Option<Pid>);

/// Starts a program in a group of its own, together with what it starts.
pub(super) fn start(command: &mut Command) -> io::Result<(Child, Family)> {
    let child = command.process_group(0).spawn()?;
    let family = i32::try_from(child.id()).ok().and_then(Pid::from_raw);
    Ok((child, Family(family)))
}

/// Ends that whole group.
pub(super) fn end(family: &Family) {
    if let Some(group) = family.0 {
        let _ = kill_process_group(group, Signal::KILL);
    }
}

/// Lets what a program has started go on when it has left itself, which it does
/// anyway.
pub(super) const fn let_go(_: &Family) {}

/// Finds a program by its name.
pub(super) fn find(program: &str, folders: &[PathBuf]) -> Option<PathBuf> {
    let mut paths = folders.iter().map(|folder| folder.join(program));
    paths.find(|path| path.is_file())
}

/// The path a folder really has.
pub(super) fn real(folder: &Path) -> io::Result<PathBuf> {
    fs::canonicalize(folder)
}

/// Words the way a program can be given them, which is any way here.
pub(super) const fn fitting(_: &Path, words: String) -> String {
    words
}
