//
//  Zoba
//  unix.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Starts and ends browsers on a Mac and on Linux.

use std::{
    ffi::OsString,
    fs, io,
    os::unix::process::CommandExt as _,
    path::Path,
    process::{Child, ChildStdin, ChildStdout, Command as Program, Stdio},
};

use rustix::process::{Pid, Signal, geteuid, kill_process_group};

use super::{CACHE, HOW};

/// What a browser puts in its profile so that no other one uses it.
const LOCKS: [&str; 3] = ["SingletonLock", "SingletonCookie", "SingletonSocket"];

/// The group that a browser and its helpers are in.
pub(super) struct Id(Option<Pid>);

#[cfg(all(test, target_os = "macos"))]
impl Id {
    /// The number the system knows the browser by.
    pub fn number(&self) -> i32 {
        self.0.map_or(0, Pid::as_raw_pid)
    }
}

/// Starts it. It reads commands from its file 3 and writes to its file 4,
/// which a shell gives it: ours are 0 and 1, and that is all that can be handed
/// on in safe code.
pub(super) fn spawn(
    program: &Path,
    profile: &Path,
) -> io::Result<(Child, Id, ChildStdin, ChildStdout)> {
    const HAND_ON: &str = "exec \"$@\" 3<&0 4>&1 </dev/null >/dev/null 2>&1";
    // One that was killed leaves them. They say on which computer it was, and
    // where that has got another name since, no other one would ever start.
    for lock in LOCKS {
        drop(fs::remove_file(profile.join(lock)));
    }
    let mut own = OsString::from("--user-data-dir=");
    own.push(profile);
    #[cfg(target_os = "macos")]
    let before = super::mac::before(profile);
    #[cfg(not(target_os = "macos"))]
    let before: Vec<OsString> = Vec::new();
    let mut child = Program::new("/bin/sh")
        .args(["-c", HAND_ON, "sh"])
        .args(before)
        .arg(program)
        .args(HOW)
        .arg(format!("--disk-cache-size={CACHE}"))
        .arg(own)
        .arg("about:blank")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        // Its helpers belong to it, and what stops Zoba by its group doesn't
        // reach them.
        .process_group(0)
        .spawn()?;
    let (to, from) = (child.stdin.take(), child.stdout.take());
    let missing = || io::Error::other("it has no pipe");
    let id = i32::try_from(child.id()).ok().and_then(Pid::from_raw);
    Ok((
        child,
        Id(id),
        to.ok_or_else(missing)?,
        from.ok_or_else(missing)?,
    ))
}

/// Why one ends as soon as it has started.
pub(super) fn why_it_ended() -> &'static str {
    if cfg!(target_os = "linux") && geteuid().is_root() {
        "it doesn't run for root"
    } else {
        "it ended at once"
    }
}

/// Ends all of them at once.
pub(super) fn end(id: &Id) {
    if let Some(id) = id.0 {
        let _ = kill_process_group(id, Signal::KILL);
    }
}
