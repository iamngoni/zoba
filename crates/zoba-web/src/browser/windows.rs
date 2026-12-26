//
//  Zoba
//  windows.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Starts and ends browsers on Windows.

use std::{
    ffi::OsString,
    io::{self, PipeReader, PipeWriter},
    path::Path,
    process::{Child, Command as Program, Stdio},
};

use zoba_windows::{Job, hand_on};

use super::{CACHE, ENDED, HOW};

/// A browser and its helpers.
pub(super) type Id = Job;

/// Starts it. It is told the numbers of its ends of two pipes, which it is
/// given when it starts.
pub(super) fn spawn(
    program: &Path,
    profile: &Path,
) -> io::Result<(Child, Id, PipeWriter, PipeReader)> {
    let (its_in, to) = io::pipe()?;
    let (from, its_out) = io::pipe()?;
    let [reads, writes] = [hand_on(&its_in)?, hand_on(&its_out)?];
    let mut own = OsString::from("--user-data-dir=");
    own.push(profile);
    let mut command = Program::new(program);
    command
        .args(HOW)
        .arg(format!("--remote-debugging-io-pipes={reads},{writes}"))
        .arg(format!("--disk-cache-size={CACHE}"))
        .arg(own)
        .arg("about:blank")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    let (child, job) = Job::start(&mut command)?;
    // Ours of its ends close here, so that it hears when Zoba is gone.
    Ok((child, job, to, from))
}

/// Why one ends as soon as it has started. It doesn't say so here.
pub(super) fn why_it_ended(_: &Id) -> String {
    ENDED.to_owned()
}

/// Ends all of them at once.
pub(super) fn end(id: &Id) {
    id.end();
}
