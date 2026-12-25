//
//  Zoba
//  windows.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Programs that end with everything they have started, on Windows.

use std::{
    fs, io,
    path::{Path, PathBuf},
    process::{Child, Command},
};

use zoba_windows::{Job, plain};

pub(super) use zoba_windows::find;

/// A program and what it starts.
pub(super) type Family = Job;

/// Starts a program without a window, together with what it starts.
pub(super) fn start(command: &mut Command) -> io::Result<(Child, Family)> {
    Job::start(command)
}

/// Ends all of them.
pub(super) fn end(family: &Family) {
    family.end();
}

/// Lets what a program has started go on when it has left itself.
pub(super) fn let_go(family: &Family) {
    // Otherwise they end now, and there is no picture.
    drop(family.let_go());
}

/// The path a folder really has.
pub(super) fn real(folder: &Path) -> io::Result<PathBuf> {
    fs::canonicalize(folder).map(|path| plain(&path))
}

/// Words the way a program can be given them. What npm installs is a script,
/// and those only take one line.
pub(super) fn fitting(program: &Path, words: String) -> String {
    let is_script = program
        .extension()
        .is_some_and(|own| own.eq_ignore_ascii_case("cmd") || own.eq_ignore_ascii_case("bat"));
    if is_script {
        words.lines().collect::<Vec<_>>().join(" ")
    } else {
        words
    }
}
