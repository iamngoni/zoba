//
//  Zoba
//  job_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for programs that Zoba starts.

use std::{
    fs,
    io::Read as _,
    path::Path,
    process::Stdio,
    thread,
    time::{Duration, Instant},
};

use super::*;

/// Waits until something is so. `PowerShell` can take very long to start.
fn until(is_so: impl Fn() -> bool) {
    let since = Instant::now();
    while !is_so() {
        assert!(since.elapsed() < Duration::from_secs(150), "it never was");
        thread::sleep(Duration::from_millis(20));
    }
}

/// A script that starts another program and waits for it. That one notes its
/// number, and holds on to a file for as long as it lives.
fn family(folder: &Path) -> Command {
    let held = folder.join("held");
    let script = folder.join("family.cmd");
    let inner = format!(
        "$f = [IO.File]::Open('{}', 'Create', 'Write', 'None'); \
         Set-Content '{}' $PID; Start-Sleep 120",
        held.display(),
        folder.join("there").display()
    );
    let lines = format!("@echo off\r\npowershell -NoProfile -Command \"{inner}\"\r\n");
    fs::write(&script, lines).unwrap();
    let mut command = Command::new(script);
    command.stdin(Stdio::null()).stdout(Stdio::null());
    command
}

/// Whether nobody holds on to that file any more.
fn is_free(folder: &Path) -> bool {
    fs::write(folder.join("held"), "").is_ok()
}

#[test]
fn all_of_a_family_end_together() {
    for by_hand in [true, false] {
        let own = tempfile::tempdir().unwrap();
        let (mut child, job) = Job::start(&mut family(own.path())).unwrap();
        until(|| own.path().join("there").exists());
        assert!(!is_free(own.path()));
        assert!(child.try_wait().unwrap().is_none());
        if by_hand {
            job.end();
            assert_eq!(child.wait().unwrap().code(), Some(1));
        }
        drop(job);
        child.wait().unwrap();
        until(|| is_free(own.path()));
    }
}

#[test]
fn what_is_let_go_goes_on() {
    let own = tempfile::tempdir().unwrap();
    let (mut child, job) = Job::start(&mut family(own.path())).unwrap();
    until(|| own.path().join("there").exists());
    job.let_go().unwrap();
    drop(job);
    thread::sleep(Duration::from_millis(200));
    assert!(child.try_wait().unwrap().is_none());
    assert!(!is_free(own.path()));
    // Nobody else would end it.
    let there = fs::read_to_string(own.path().join("there")).unwrap();
    crate::testing::kill(there.trim());
    child.wait().unwrap();
}

#[test]
fn one_that_ends_by_itself_says_how() {
    let mut command = Command::new("cmd");
    command
        .args(["/c", "echo done& exit 3"])
        .stdout(Stdio::piped());
    let (mut child, job) = Job::start(&mut command).unwrap();
    let mut said = String::new();
    let mut from = child.stdout.take().unwrap();
    from.read_to_string(&mut said).unwrap();
    assert_eq!(said.trim(), "done");
    assert_eq!(child.wait().unwrap().code(), Some(3));
    // There is nobody left, and that is fine.
    job.end();
}

#[test]
fn an_end_of_a_pipe_can_be_handed_on() {
    let (mut from, to) = io::pipe().unwrap();
    let number = hand_on(&to).unwrap();
    let write = format!(
        "$h = New-Object Microsoft.Win32.SafeHandles.SafeFileHandle([IntPtr]{number}, $true); \
         $f = New-Object IO.FileStream($h, 'Write'); $f.WriteByte(42); $f.Dispose()"
    );
    let mut command = Command::new("powershell");
    command.args(["-NoProfile", "-Command", &write]);
    let (mut child, _job) = Job::start(&mut command).unwrap();
    drop(to);
    let mut said = Vec::new();
    // This ends because nobody else has the other end any more.
    from.read_to_end(&mut said).unwrap();
    assert_eq!(said, [42]);
    child.wait().unwrap();
}

#[test]
fn what_is_not_there_does_not_start() {
    let error = Job::start(&mut Command::new("no-such-program")).unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::NotFound);
    // A program that has gone can't be woken.
    let mut child = quiet(Command::new("cmd").args(["/c", "exit"]))
        .spawn()
        .unwrap();
    child.wait().unwrap();
    until(|| wake(child.id()).is_err());
}

#[test]
fn a_quiet_program_has_no_window() {
    let ask = "Add-Type -Name W -Namespace N -MemberDefinition \
        '[DllImport(\"kernel32.dll\")] public static extern IntPtr GetConsoleWindow();'; \
        [N.W]::GetConsoleWindow()";
    let mut command = Command::new("powershell");
    let said = quiet(command.args(["-NoProfile", "-Command", ask]))
        .output()
        .unwrap();
    assert_eq!(String::from_utf8_lossy(&said.stdout).trim(), "0");
}
