//
//  Zoba
//  testing.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What tests need that other systems have programs for.
#![allow(clippy::unwrap_used, clippy::expect_used, reason = "only tests use it")]

use std::{
    ffi::OsStr,
    fs,
    path::{Path, PathBuf},
    process::Command,
};

use windows::{
    Win32::System::RestartManager::{
        CCH_RM_SESSION_KEY, RM_PROCESS_INFO, RmEndSession, RmGetList, RmRegisterResources,
        RmStartSession,
    },
    core::{HSTRING, PCWSTR, PWSTR},
};

use crate::{Folder, find, folder};

/// Puts a script for a shell in a folder, as a program with this name. It is
/// made the way npm makes them, and the shell is the one that comes with git.
/// Gives what has to be started.
///
/// # Panics
///
/// When git isn't here, or nothing can be written there.
#[expect(clippy::must_use_candidate, reason = "it can be found by its name too")]
pub fn program(at: &Path, name: &str, script: &str) -> PathBuf {
    let programs = folder(Folder::ProgramFiles).unwrap();
    let shell = find("sh", &[programs.join(r"Git\bin")]).expect("these tests need git");
    fs::write(at.join(name), script).unwrap();
    let start = format!("@\"{}\" \"%~dp0{name}\" %*\r\n", shell.display());
    let own = at.join(format!("{name}.cmd"));
    fs::write(&own, start).unwrap();
    own
}

/// A path as a shell's script takes it, where a backslash is something else.
#[must_use]
pub fn in_script(path: &Path) -> String {
    path.display().to_string().replace('\\', "/")
}

/// The numbers of the programs that have a file open.
///
/// # Panics
///
/// When Windows doesn't want to say.
#[must_use]
pub fn users_of(path: &Path) -> Vec<u32> {
    let mut session = 0;
    let mut key = [0_u16; CCH_RM_SESSION_KEY as usize + 1];
    // SAFETY: there is room for the number, and for the key with its zero.
    unsafe { RmStartSession(&raw mut session, None, PWSTR(key.as_mut_ptr())) }
        .ok()
        .unwrap();
    let name = HSTRING::from(path);
    // SAFETY: the name ends with a zero and lives longer than this.
    unsafe { RmRegisterResources(session, Some(&[PCWSTR(name.as_ptr())]), None, None) }
        .ok()
        .unwrap();
    let mut all = vec![RM_PROCESS_INFO::default(); 16];
    let (mut needed, mut count, mut why) = (0, 16, 0);
    // SAFETY: there is room for as many as `count` says.
    let listed = unsafe {
        RmGetList(
            session,
            &raw mut needed,
            &raw mut count,
            Some(all.as_mut_ptr()),
            &raw mut why,
        )
    };
    // SAFETY: the session was begun here, and ends once.
    unsafe { RmEndSession(session) }.ok().unwrap();
    listed.ok().unwrap();
    all.truncate(count as usize);
    all.iter().map(|own| own.Process.dwProcessId).collect()
}

/// Whether a program with this number still runs.
///
/// # Panics
///
/// When there is no list of them.
#[must_use]
pub fn is_running(program: &str) -> bool {
    let only = format!("PID eq {program}");
    let list = Command::new("tasklist")
        .args(["/NH", "/FI", &only])
        .output();
    String::from_utf8_lossy(&list.unwrap().stdout).contains(program)
}

/// Ends a program by force, and nothing it started.
///
/// # Panics
///
/// When it can't be ended.
pub fn kill(program: impl AsRef<OsStr>) {
    let done = Command::new("taskkill")
        .args(["/F", "/PID"])
        .arg(program)
        .output();
    assert!(done.unwrap().status.success());
}

#[cfg(test)]
#[path = "testing_tests.rs"]
mod tests;
