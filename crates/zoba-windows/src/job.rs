//
//  Zoba
//  job.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Programs Zoba starts: without a window of their own, and gone with
//! everything they started when Zoba is done with them.

use std::{
    io,
    os::windows::{
        io::{AsRawHandle, OwnedHandle},
        process::CommandExt as _,
    },
    process::{Child, Command},
};

use windows::{
    Win32::{
        Foundation::{ERROR_NO_MORE_FILES, HANDLE, HANDLE_FLAG_INHERIT, SetHandleInformation},
        System::{
            Diagnostics::ToolHelp::{
                CreateToolhelp32Snapshot, TH32CS_SNAPTHREAD, THREADENTRY32, Thread32First,
                Thread32Next,
            },
            JobObjects::{
                AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT,
                JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
                JobObjectExtendedLimitInformation, SetInformationJobObject, TerminateJobObject,
            },
            Threading::{
                CREATE_NO_WINDOW, CREATE_SUSPENDED, OpenThread, ResumeThread, THREAD_SUSPEND_RESUME,
            },
        },
    },
    core::PCWSTR,
};

use crate::handle::{is, own, raw, wrong};

/// Keeps a program for the command line from opening a window for it.
pub fn quiet(command: &mut Command) -> &mut Command {
    command.creation_flags(CREATE_NO_WINDOW.0)
}

/// Lets the programs that are started from now on use something of ours, such
/// as one end of a pipe. Gives the number that it has for them too. It is
/// theirs until ours is closed, so that should be right after they start.
///
/// # Errors
///
/// Says why it can't be handed on.
pub fn hand_on(own: &impl AsRawHandle) -> io::Result<usize> {
    let own = raw(own);
    // SAFETY: it is open.
    unsafe { SetHandleInformation(own, HANDLE_FLAG_INHERIT.0, HANDLE_FLAG_INHERIT) }
        .map_err(|error| wrong(&error))?;
    Ok(own.0.addr())
}

/// A program and everything it starts. All of them end with this, also when
/// Zoba is ended by force.
#[derive(Debug)]
pub struct Job(OwnedHandle);

impl Job {
    /// Starts a program quietly. Nothing it starts can get away.
    ///
    /// # Errors
    ///
    /// Says why it can't be started.
    pub fn start(command: &mut Command) -> io::Result<(Child, Self)> {
        let job = Self::new()?;
        // It must not run before it belongs to the job, or what it starts at
        // once wouldn't belong to it.
        let how = CREATE_NO_WINDOW | CREATE_SUSPENDED;
        let mut child = command.creation_flags(how.0).spawn()?;
        // SAFETY: both are open.
        let begun = unsafe { AssignProcessToJobObject(raw(&job.0), raw(&child)) }
            .map_err(|error| wrong(&error))
            .and_then(|()| wake(child.id()));
        if let Err(error) = begun {
            drop(child.kill());
            drop(child.wait());
            return Err(error);
        }
        Ok((child, job))
    }

    fn new() -> io::Result<Self> {
        // SAFETY: it has no name and the usual rights, so nothing is read.
        let made = unsafe { CreateJobObjectW(None, PCWSTR::null()) };
        let made = made.map_err(|error| wrong(&error))?;
        // SAFETY: it was just made, and nobody else has it.
        let job = Self(unsafe { own(made) });
        job.limit(JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE)?;
        Ok(job)
    }

    /// Lets everything that still runs go on without us.
    ///
    /// # Errors
    ///
    /// Says why it can't, and then all of it ends with this.
    pub fn let_go(&self) -> io::Result<()> {
        self.limit(JOB_OBJECT_LIMIT::default())
    }

    fn limit(&self, how: JOB_OBJECT_LIMIT) -> io::Result<()> {
        let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        limits.BasicLimitInformation.LimitFlags = how;
        let long = u32::try_from(size_of_val(&limits)).map_err(io::Error::other)?;
        // SAFETY: that kind of limits is what is there, as long as it says.
        let set = unsafe {
            SetInformationJobObject(
                raw(&self.0),
                JobObjectExtendedLimitInformation,
                (&raw const limits).cast(),
                long,
            )
        };
        set.map_err(|error| wrong(&error))
    }

    /// Ends all of it at once.
    pub fn end(&self) {
        // When this can't be done, nobody is there any more.
        // SAFETY: the job is open.
        drop(unsafe { TerminateJobObject(raw(&self.0), 1) });
    }
}

/// Lets a program run that was started asleep. It has one thread, which only
/// a list of all there are tells.
fn wake(program: u32) -> io::Result<()> {
    // SAFETY: this only makes a list.
    let list = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0) };
    let list = list.map_err(|error| wrong(&error))?;
    // SAFETY: it was just made, and nobody else has it.
    let list = unsafe { own(list) };
    let mut entry = THREADENTRY32 {
        dwSize: u32::try_from(size_of::<THREADENTRY32>()).map_err(io::Error::other)?,
        ..THREADENTRY32::default()
    };
    let mut step: unsafe fn(HANDLE, *mut THREADENTRY32) -> windows::core::Result<()> =
        Thread32First;
    loop {
        // SAFETY: the list is open, and the entry says how long it is.
        match unsafe { step(raw(&list), &raw mut entry) } {
            Err(error) if is(&error, ERROR_NO_MORE_FILES) => {
                return Err(io::Error::other("it has gone already"));
            }
            done => done.map_err(|error| wrong(&error))?,
        }
        if entry.th32OwnerProcessID == program {
            break;
        }
        step = Thread32Next;
    }
    // SAFETY: nothing is handed over but a number.
    let thread = unsafe { OpenThread(THREAD_SUSPEND_RESUME, false, entry.th32ThreadID) };
    let thread = thread.map_err(|error| wrong(&error))?;
    // SAFETY: it was just opened, and nobody else has it.
    let thread = unsafe { own(thread) };
    // SAFETY: the thread is open, and may be woken with this.
    if unsafe { ResumeThread(raw(&thread)) } == u32::MAX {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

#[cfg(test)]
#[path = "job_tests.rs"]
mod tests;
