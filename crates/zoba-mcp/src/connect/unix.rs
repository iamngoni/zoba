//
//  Zoba
//  unix.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What the shell of the person using a Mac or Linux knows.

use std::{
    ffi::{OsStr, OsString},
    io::Read as _,
    os::unix::ffi::OsStringExt as _,
    path::PathBuf,
    process::{Command, Stdio},
    sync::mpsc,
    thread,
    time::Duration,
};

/// The shell of whoever hasn't said which one they use.
#[must_use]
pub fn usual_shell() -> OsString {
    if cfg!(target_os = "macos") {
        "/bin/zsh".into()
    } else {
        "/bin/sh".into()
    }
}

/// Finds a program by its name in some folders.
pub(super) fn find(program: &str, folders: &[PathBuf]) -> Option<PathBuf> {
    let paths = folders.iter().map(|folder| folder.join(program));
    paths.into_iter().find(|path| path.is_file())
}

/// Commands never open a window of their own here.
pub(super) const fn quiet(command: &mut Command) -> &mut Command {
    command
}

/// Where a shell of the user's finds programs. An app that is opened with a
/// click only knows the folders that every Mac has. A shell that takes longer
/// than `most` isn't waited for.
#[must_use]
pub fn path_of_shell(shell: &OsStr, most: Duration) -> Option<OsString> {
    // Shells greet people, so what is wanted needs a mark on both sides.
    const MARK: &[u8] = b"<zoba>";
    let mut child = Command::new(shell)
        .args(["-lic", "printf '<zoba>%s<zoba>' \"$PATH\""])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut said = child.stdout.take()?;
    let (tell, told) = mpsc::channel();
    let reading = thread::Builder::new().spawn(move || {
        let mut words = Vec::new();
        // What was said until then may be enough.
        drop(said.read_to_end(&mut words));
        drop(tell.send(words));
    });
    let words = reading.ok().and_then(|_| told.recv_timeout(most).ok());
    // It may still be there when something it started keeps it.
    drop(child.kill());
    drop(child.wait());
    let words = words?;
    let find = |from: &[u8]| from.windows(MARK.len()).position(|own| own == MARK);
    let rest = &words[find(&words)? + MARK.len()..];
    let path = &rest[..find(rest)?];
    (!path.is_empty()).then(|| OsString::from_vec(path.to_vec()))
}
