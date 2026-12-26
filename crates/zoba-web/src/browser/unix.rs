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
    fs,
    io::{self, BufRead as _, BufReader, Read as _},
    os::unix::process::CommandExt as _,
    path::Path,
    process::{Child, ChildStderr, ChildStdin, ChildStdout, Command as Program, Stdio},
    sync::{Arc, Mutex},
    thread,
    time::{Duration, Instant},
};

use rustix::process::{Pid, Signal, geteuid, kill_process_group};

use super::{CACHE, ENDED, HOW, lock};

/// What a browser puts in its profile so that no other one uses it.
const LOCKS: [&str; 3] = ["SingletonLock", "SingletonCookie", "SingletonSocket"];

/// How long it may take until everything is read that one said at its end.
const TO_SAY: Duration = Duration::from_millis(500);

/// The most letters of what one says when it can't start.
const SAID: usize = 300;

/// A browser and its helpers.
pub(super) struct Id {
    /// The group they are in.
    group: Option<Pid>,
    /// What stopped it, in its own words. Whoever listens has this too.
    stopped: Arc<Mutex<Option<String>>>,
}

#[cfg(all(test, target_os = "macos"))]
impl Id {
    /// The number the system knows the browser by.
    pub fn number(&self) -> i32 {
        self.group.map_or(0, Pid::as_raw_pid)
    }
}

/// Starts it. It reads commands from its file 3 and writes to its file 4,
/// which a shell gives it: ours are 0 and 1, and that is all that can be handed
/// on in safe code. What it says about itself goes to 2.
pub(super) fn spawn(
    program: &Path,
    profile: &Path,
) -> io::Result<(Child, Id, ChildStdin, ChildStdout)> {
    const HAND_ON: &str = "exec \"$@\" 3<&0 4>&1 </dev/null >/dev/null";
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
        .stderr(Stdio::piped())
        // Its helpers belong to it, and what stops Zoba by its group doesn't
        // reach them.
        .process_group(0)
        .spawn()?;
    let (to, from) = (child.stdin.take(), child.stdout.take());
    let missing = || io::Error::other("it has no pipe");
    let id = Id {
        group: i32::try_from(child.id()).ok().and_then(Pid::from_raw),
        stopped: Arc::default(),
    };
    if let Some(says) = child.stderr.take() {
        listen(says, Arc::clone(&id.stopped))?;
    }
    Ok((
        child,
        id,
        to.ok_or_else(missing)?,
        from.ok_or_else(missing)?,
    ))
}

/// Listens to what one says about itself as long as it runs, and keeps what
/// stops it. Without a listener it would wait for one.
fn listen(says: ChildStderr, stopped: Arc<Mutex<Option<String>>>) -> io::Result<()> {
    let hears = move || {
        let mut says = BufReader::new(says);
        let mut line = Vec::new();
        let most = 1 << 16;
        while (&mut says)
            .take(most)
            .read_until(b'\n', &mut line)
            .is_ok_and(|read| read > 0)
        {
            if let Some(why) = what_stops_it(&String::from_utf8_lossy(&line)) {
                lock(&stopped).get_or_insert(why);
            }
            line.clear();
        }
    };
    let thread = thread::Builder::new().name("browser's words".to_owned());
    thread.spawn(hears).map(drop)
}

/// What stops a browser, from a line it says, without when and where in its
/// code that was. Most of its lines are about something else.
fn what_stops_it(line: &str) -> Option<String> {
    const MISSES: &str = "error while loading shared libraries";
    let own = line.split_once(":FATAL:").map(|(_, rest)| rest);
    let own = own
        .and_then(|rest| rest.split_once("] "))
        .map(|(_, own)| own);
    // This is what the system says for it.
    let own = own.or_else(|| line.find(MISSES).map(|at| &line[at..]))?;
    let mut said = String::new();
    // The first sentences say what is wrong, and later ones what else there is.
    for sentence in own.trim().split_inclusive(". ") {
        if !said.is_empty() && said.chars().count() + sentence.chars().count() > SAID {
            break;
        }
        said.push_str(sentence);
    }
    let said = said.trim_end_matches(['.', ' ']);
    (!said.is_empty()).then(|| said.to_owned())
}

/// Why one ends as soon as it has started.
pub(super) fn why_it_ended(id: &Id) -> String {
    if cfg!(target_os = "linux") && geteuid().is_root() {
        return "it doesn't run for root".to_owned();
    }
    // What it says comes another way than its answers do.
    let start = Instant::now();
    while Arc::strong_count(&id.stopped) > 1 && start.elapsed() < TO_SAY {
        thread::sleep(Duration::from_millis(5));
    }
    let own = lock(&id.stopped).clone();
    own.unwrap_or_else(|| ENDED.to_owned())
}

/// Ends all of them at once.
pub(super) fn end(id: &Id) {
    if let Some(group) = id.group {
        let _ = kill_process_group(group, Signal::KILL);
    }
}

#[cfg(test)]
#[path = "unix_tests.rs"]
mod tests;
