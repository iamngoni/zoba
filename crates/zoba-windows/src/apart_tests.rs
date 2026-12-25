//
//  Zoba
//  apart_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for programs that go on alone.

use std::{
    process::Stdio,
    sync::atomic::{AtomicUsize, Ordering},
    time::Instant,
};

use super::*;

#[test]
fn a_program_is_started_whatever_job_this_one_is_in() {
    let mut command = Command::new("cmd");
    let done = apart(command.args(["/c", "echo hello"])).output().unwrap();
    assert_eq!(done.stdout, b"hello\r\n");
}

#[test]
fn whoever_listens_does_not_wait_for_what_goes_on() {
    // This starts itself again, as the program in the middle.
    const MIDDLE: &str = "ZOBA_TEST_MIDDLE";
    if std::env::var_os(MIDDLE).is_some() {
        let mut slow = Command::new("ping");
        slow.args(["-n", "20", "127.0.0.1"]);
        slow.stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        let own = apart(&mut slow).spawn().unwrap();
        // It goes on alone, and ends by itself.
        std::mem::forget(own);
        return;
    }
    let since = Instant::now();
    let own = std::env::current_exe().unwrap();
    let done = Command::new(own)
        .args([
            "--exact",
            "apart::tests::whoever_listens_does_not_wait_for_what_goes_on",
        ])
        .env(MIDDLE, "1")
        .stdin(Stdio::piped())
        .output()
        .unwrap();
    assert!(done.status.success());
    assert!(String::from_utf8_lossy(&done.stdout).contains("1 passed"));
    assert!(since.elapsed() < Duration::from_secs(12), "it waited");
}

#[test]
fn it_is_known_when_to_stop() {
    static TIMES: AtomicUsize = AtomicUsize::new(0);
    when_told_to_stop(|| {
        TIMES.fetch_add(1, Ordering::SeqCst);
    })
    .unwrap();
    assert!(when_told_to_stop(|| {}).is_err(), "only one thing is done");
    // SAFETY: this is what Windows would do, and it touches nothing else.
    assert!(unsafe { told(CTRL_C_EVENT) }.as_bool());
    assert_eq!(TIMES.load(Ordering::SeqCst), 1);
}
