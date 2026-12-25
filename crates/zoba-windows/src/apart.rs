//
//  Zoba
//  apart.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Programs that go on when whoever started them is gone, and what ends them.

use std::{
    io,
    os::windows::{io::AsRawHandle, process::CommandExt as _},
    process::Command,
    sync::OnceLock,
    thread,
    time::Duration,
};

use windows::{
    Win32::{
        Foundation::{HANDLE_FLAG_INHERIT, HANDLE_FLAGS, SetHandleInformation},
        System::{
            Console::{CTRL_BREAK_EVENT, CTRL_C_EVENT, SetConsoleCtrlHandler},
            JobObjects::{
                JOB_OBJECT_LIMIT_BREAKAWAY_OK, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
                JobObjectExtendedLimitInformation, QueryInformationJobObject,
            },
            Threading::{
                CREATE_BREAKAWAY_FROM_JOB, CREATE_NEW_PROCESS_GROUP, CREATE_NO_WINDOW,
                PROCESS_CREATION_FLAGS,
            },
        },
        UI::WindowsAndMessaging::{ASFW_ANY, AllowSetForegroundWindow},
    },
    core::BOOL,
};

use crate::handle::{raw, wrong};

/// How long Windows gives a program to put its things away when the user logs
/// off or closes the command line it runs in.
const TO_FINISH: Duration = Duration::from_secs(5);

/// Has a program go on when whoever starts it is stopped, and without a window
/// for the command line.
pub fn apart(command: &mut Command) -> &mut Command {
    let mut how = CREATE_NO_WINDOW | CREATE_NEW_PROCESS_GROUP;
    // An agent may keep everything it starts together, to end it all at once.
    // Not all of them let anything out, and asking then starts nothing.
    if lets_out() {
        how |= CREATE_BREAKAWAY_FROM_JOB;
    }
    let PROCESS_CREATION_FLAGS(how) = how;
    keep_ours();
    command.creation_flags(how)
}

/// Lets any other program come to the front, while this one is there. Otherwise
/// only its button in the taskbar would blink.
pub fn let_in_front() {
    // When this one isn't in front itself, it can't give that away.
    // SAFETY: nothing is handed over but a number.
    drop(unsafe { AllowSetForegroundWindow(ASFW_ANY) });
}

/// Whether programs may leave the job this one is in.
fn lets_out() -> bool {
    let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
    let Ok(long) = u32::try_from(size_of_val(&limits)) else {
        return false;
    };
    // SAFETY: that kind of limits is what there is room for, as long as it
    // says. Without a job, the one this program is in is meant.
    let asked = unsafe {
        QueryInformationJobObject(
            None,
            JobObjectExtendedLimitInformation,
            (&raw mut limits).cast(),
            long,
            None,
        )
    };
    let flags = limits.BasicLimitInformation.LimitFlags;
    asked.is_ok() && flags.contains(JOB_OBJECT_LIMIT_BREAKAWAY_OK)
}

/// Keeps what this program reads and writes from what it starts. Otherwise
/// whoever listens to this one would wait for the others to end as well.
///
/// Nothing may be asked about them, not even whether they are a command line's.
/// While another thread waits to hear something from a pipe, Windows only
/// answers when that is over, and `zoba mcp` always waits for its agent.
fn keep_ours() {
    fn keep(own: &impl AsRawHandle) {
        if own.as_raw_handle().is_null() {
            return;
        }
        // What can't be kept was never handed on.
        // SAFETY: a program's own ways in and out stay open as long as it runs.
        let kept =
            unsafe { SetHandleInformation(raw(own), HANDLE_FLAG_INHERIT.0, HANDLE_FLAGS(0)) };
        drop(kept);
    }
    keep(&io::stdin());
    keep(&io::stdout());
    keep(&io::stderr());
}

/// What there is to do when this program is told to stop.
static STOP: OnceLock<Box<dyn Fn() + Send + Sync>> = OnceLock::new();

/// Does something when this program is told to stop: with Ctrl and C, by
/// closing the command line it runs in, or because the user logs off. Then it
/// has a few seconds to end by itself.
///
/// # Errors
///
/// Says why nobody can tell it, or that something else is done then already.
pub fn when_told_to_stop(stop: impl Fn() + Send + Sync + 'static) -> io::Result<()> {
    if STOP.set(Box::new(stop)).is_err() {
        return Err(io::ErrorKind::AlreadyExists.into());
    }
    // SAFETY: `told` is there for as long as the program runs.
    unsafe { SetConsoleCtrlHandler(Some(told), true) }.map_err(|error| wrong(&error))
}

/// Windows calls this in a thread of its own.
unsafe extern "system" fn told(how: u32) -> BOOL {
    if let Some(stop) = STOP.get() {
        stop();
    }
    if how != CTRL_C_EVENT && how != CTRL_BREAK_EVENT {
        // The program is ended as soon as this returns.
        thread::sleep(TO_FINISH);
    }
    true.into()
}

#[cfg(test)]
#[path = "apart_tests.rs"]
mod tests;
