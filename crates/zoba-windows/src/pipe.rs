//
//  Zoba
//  pipe.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! The connection between Zoba and an agent's side on Windows: a named pipe
//! that only the user who runs Zoba can open.
//!
//! Any program can make a pipe with any name that is free. So whoever comes in
//! also looks who the pipe belongs to, and nobody on another computer is let
//! in.
//!
//! A pipe that isn't overlapped does one thing at a time: while one thread
//! waits to hear something, no other could say anything. That is why each
//! read and write here has an event of its own.

use std::{
    io::{self, Read, Write},
    net::Shutdown,
    os::windows::io::OwnedHandle,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    thread,
    time::{Duration, Instant},
};

use windows::{
    Win32::{
        Foundation::{
            ERROR_ACCESS_DENIED, ERROR_BROKEN_PIPE, ERROR_IO_PENDING, ERROR_NO_DATA,
            ERROR_PIPE_BUSY, ERROR_PIPE_CONNECTED, ERROR_PIPE_NOT_CONNECTED, GENERIC_READ,
            GENERIC_WRITE, HANDLE, WAIT_OBJECT_0, WAIT_TIMEOUT,
        },
        Security::{
            Authorization::{
                ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW,
                GetSecurityInfo, SDDL_REVISION_1, SE_KERNEL_OBJECT,
            },
            GetTokenInformation, OWNER_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR, PSID,
            SECURITY_ATTRIBUTES, TOKEN_QUERY, TOKEN_USER, TokenUser,
        },
        Storage::FileSystem::{
            CreateFileW, FILE_FLAG_FIRST_PIPE_INSTANCE, FILE_FLAG_OVERLAPPED, FILE_SHARE_NONE,
            OPEN_EXISTING, PIPE_ACCESS_DUPLEX, ReadFile, SECURITY_IDENTIFICATION,
            SECURITY_SQOS_PRESENT, WriteFile,
        },
        System::{
            IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED},
            Pipes::{
                ConnectNamedPipe, CreateNamedPipeW, PIPE_READMODE_BYTE, PIPE_REJECT_REMOTE_CLIENTS,
                PIPE_TYPE_BYTE, PIPE_UNLIMITED_INSTANCES, PIPE_WAIT,
            },
            Threading::{
                CreateEventW, GetCurrentProcess, INFINITE, OpenProcessToken, SetEvent,
                WaitForMultipleObjects,
            },
        },
    },
    core::{HSTRING, PCWSTR, PWSTR},
};

use crate::handle::{Lent, is, own, raw, wrong};

/// How much one side can say before the other listens.
const ROOM: u32 = 1 << 16;

/// How long somebody who comes in waits while nobody opens. Whoever closes the
/// door has said so by then.
const TO_LET_IN: Duration = Duration::from_millis(500);

/// How long a pipe may still be there after everybody has left.
const TO_GO: Duration = Duration::from_secs(2);

/// How long to wait between two looks.
const A_MOMENT: Duration = Duration::from_millis(5);

/// Whether the other side has left.
fn has_left(error: &windows::core::Error) -> bool {
    [ERROR_BROKEN_PIPE, ERROR_PIPE_NOT_CONNECTED, ERROR_NO_DATA]
        .into_iter()
        .any(|code| is(error, code))
}

fn event() -> io::Result<OwnedHandle> {
    // SAFETY: it has no name and no attributes, so nothing is read.
    let made = unsafe { CreateEventW(None, true, false, PCWSTR::null()) };
    let made = made.map_err(|error| wrong(&error))?;
    // SAFETY: it was just made, and nobody else has it.
    Ok(unsafe { own(made) })
}

fn spelled(sid: PSID) -> io::Result<String> {
    let mut text = PWSTR::null();
    // SAFETY: the caller has a valid SID, and `text` is ours to be written to.
    unsafe { ConvertSidToStringSidW(sid, &raw mut text) }.map_err(|error| wrong(&error))?;
    let _lent = Lent(text.0.cast());
    // SAFETY: it was just made, ends with a zero, and goes after this.
    unsafe { text.to_string() }.map_err(io::Error::other)
}

/// Who runs this program, as Windows spells it.
fn user() -> io::Result<String> {
    let mut token = HANDLE::default();
    // SAFETY: this process has a token, and `token` is ours to be written to.
    unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &raw mut token) }
        .map_err(|error| wrong(&error))?;
    // SAFETY: it was just opened, and nobody else has it.
    let token = unsafe { own(token) };
    // Numbers of eight bytes, because the start of it holds a pointer.
    let mut about = [0_u64; 32];
    let long = u32::try_from(size_of_val(&about)).map_err(io::Error::other)?;
    let mut used = 0;
    // SAFETY: Windows writes at most `long` bytes, and there are as many.
    unsafe {
        GetTokenInformation(
            raw(&token),
            TokenUser,
            Some(about.as_mut_ptr().cast()),
            long,
            &raw mut used,
        )
    }
    .map_err(|error| wrong(&error))?;
    // SAFETY: that was asked for, it is there now, and has the right alignment.
    let sid = unsafe { (*about.as_ptr().cast::<TOKEN_USER>()).User.Sid };
    spelled(sid)
}

/// Who a pipe belongs to.
fn owner(pipe: &OwnedHandle) -> io::Result<String> {
    let mut sid = PSID::default();
    let mut about = PSECURITY_DESCRIPTOR::default();
    // SAFETY: the pipe is open, and both places are ours to be written to.
    let done = unsafe {
        GetSecurityInfo(
            raw(pipe),
            SE_KERNEL_OBJECT,
            OWNER_SECURITY_INFORMATION,
            Some(&raw mut sid),
            None,
            None,
            None,
            Some(&raw mut about),
        )
    };
    done.ok().map_err(|error| wrong(&error))?;
    let _lent = Lent(about.0);
    spelled(sid)
}

/// The name of the pipe for the Zoba that keeps its things in a folder that
/// has this number.
#[must_use]
pub fn named(number: u64) -> PathBuf {
    PathBuf::from(format!(r"\\.\pipe\zoba-{number:016x}"))
}

/// A place at the pipe where one can come in.
fn place(path: &Path, is_first: bool) -> io::Result<OwnedHandle> {
    let user = user()?;
    // It belongs to the user, and nobody else may do anything with it, not
    // even what is usual for administrators and guests.
    let rights = HSTRING::from(format!("O:{user}D:P(A;;GA;;;{user})"));
    let mut about = PSECURITY_DESCRIPTOR::default();
    // SAFETY: the text ends with a zero, and `about` is ours to be written to.
    unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            &rights,
            SDDL_REVISION_1,
            &raw mut about,
            None,
        )
    }
    .map_err(|error| wrong(&error))?;
    let _lent = Lent(about.0);
    let rights = SECURITY_ATTRIBUTES {
        nLength: u32::try_from(size_of::<SECURITY_ATTRIBUTES>()).map_err(io::Error::other)?,
        lpSecurityDescriptor: about.0,
        // What Zoba starts has no business here.
        bInheritHandle: false.into(),
    };
    let mut how = PIPE_ACCESS_DUPLEX | FILE_FLAG_OVERLAPPED;
    if is_first {
        how |= FILE_FLAG_FIRST_PIPE_INSTANCE;
    }
    // SAFETY: the name ends with a zero, and the rights live until this is
    // over.
    let made = unsafe {
        CreateNamedPipeW(
            &HSTRING::from(path),
            how,
            PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
            PIPE_UNLIMITED_INSTANCES,
            ROOM,
            ROOM,
            0,
            Some(&raw const rights),
        )
    };
    if made.is_invalid() {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: it was just made, and nobody else has it.
    Ok(unsafe { own(made) })
}

/// How something with a pipe ended.
enum End {
    /// So many bytes came or went.
    Done(u32),
    /// The other side has left.
    Left,
    /// This side has hung up.
    HungUp,
    /// Nothing happened in time.
    TooLong,
}

/// Begins something with a pipe and waits for it. Whatever happens, Windows is
/// done with everything it was lent when this returns.
fn wait(
    pipe: &OwnedHandle,
    hung_up: Option<&OwnedHandle>,
    most: Option<Duration>,
    begin: impl FnOnce(*mut OVERLAPPED) -> windows::core::Result<()>,
) -> io::Result<End> {
    let done = event()?;
    let mut work = OVERLAPPED {
        hEvent: raw(&done),
        ..OVERLAPPED::default()
    };
    // From here on only this pointer is used, because Windows writes there.
    let work = &raw mut work;
    match begin(work) {
        Ok(()) => {}
        Err(error) if is(&error, ERROR_IO_PENDING) => {}
        Err(error) if is(&error, ERROR_PIPE_CONNECTED) => return Ok(End::Done(0)),
        Err(error) if has_left(&error) => return Ok(End::Left),
        Err(error) => return Err(wrong(&error)),
    }
    let mut events = vec![raw(&done)];
    events.extend(hung_up.map(raw));
    // A moment too long is better than one that never ends.
    let most = most.map_or(INFINITE, |most| {
        u32::try_from(most.as_millis().max(1)).unwrap_or(INFINITE - 1)
    });
    // SAFETY: both events are open for as long as this runs.
    let came = unsafe { WaitForMultipleObjects(&events, false, most) };
    if came != WAIT_OBJECT_0 {
        // It may be done by now. Then this does nothing, and the bytes count.
        // SAFETY: the pipe is open, and the work is where it was begun.
        drop(unsafe { CancelIoEx(raw(pipe), Some(work)) });
    }
    let mut count = 0;
    // SAFETY: the same, and this waits until Windows lets go of the work.
    let ended = unsafe { GetOverlappedResult(raw(pipe), work, &raw mut count, true) };
    match ended {
        Ok(()) => Ok(End::Done(count)),
        Err(error) if has_left(&error) => Ok(End::Left),
        Err(_) if came == WAIT_TIMEOUT => Ok(End::TooLong),
        Err(_) if came != WAIT_OBJECT_0 => Ok(End::HungUp),
        Err(error) => Err(wrong(&error)),
    }
}

/// What the copies of a line share.
#[derive(Debug)]
struct Shared {
    /// `None` once somebody has hung up. The pipe is closed when the last who
    /// still uses it lets go, and what was said before still arrives.
    pipe: Mutex<Option<Arc<OwnedHandle>>>,
    hung_up: OwnedHandle,
    most: Mutex<Option<Duration>>,
}

fn lock<T>(own: &Mutex<T>) -> MutexGuard<'_, T> {
    own.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A connection. Copies are the same one, as those of a socket are.
#[derive(Debug)]
pub struct Line(Arc<Shared>);

impl Line {
    fn on(pipe: OwnedHandle) -> io::Result<Self> {
        Ok(Self(Arc::new(Shared {
            pipe: Mutex::new(Some(Arc::new(pipe))),
            hung_up: event()?,
            most: Mutex::new(None),
        })))
    }

    /// Goes to where somebody listens.
    ///
    /// # Errors
    ///
    /// Says when nobody is there, or when the pipe is somebody else's.
    pub fn connect(path: &Path) -> io::Result<Self> {
        let name = HSTRING::from(path);
        let since = Instant::now();
        let pipe = loop {
            // Whoever has made the pipe only learns who this is, and can't act
            // in the user's name.
            // SAFETY: the name ends with a zero, and nothing else is read.
            let opened = unsafe {
                CreateFileW(
                    &name,
                    (GENERIC_READ | GENERIC_WRITE).0,
                    FILE_SHARE_NONE,
                    None,
                    OPEN_EXISTING,
                    FILE_FLAG_OVERLAPPED | SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION,
                    None,
                )
            };
            match opened {
                // SAFETY: it was just opened, and nobody else has it.
                Ok(pipe) => break unsafe { own(pipe) },
                // Somebody else came in right now, or the door is closing.
                Err(error) if is(&error, ERROR_PIPE_BUSY) => {
                    if since.elapsed() > TO_LET_IN {
                        return Err(io::ErrorKind::ConnectionRefused.into());
                    }
                    thread::sleep(A_MOMENT);
                }
                Err(error) => return Err(wrong(&error)),
            }
        };
        if owner(&pipe)? != user()? {
            let what = format!("{} belongs to somebody else", path.display());
            return Err(io::Error::new(io::ErrorKind::PermissionDenied, what));
        }
        Self::on(pipe)
    }

    /// The same connection once more, to listen and talk at the same time.
    ///
    /// # Errors
    ///
    /// None: a pipe can always be shared. Sockets can't.
    pub fn try_clone(&self) -> io::Result<Self> {
        Ok(Self(Arc::clone(&self.0)))
    }

    /// How long to wait for the other side to say something.
    ///
    /// # Errors
    ///
    /// None here either.
    pub fn set_read_timeout(&self, most: Option<Duration>) -> io::Result<()> {
        *lock(&self.0.most) = most;
        Ok(())
    }

    /// Hangs up, for all copies. A pipe can't be closed in one direction only,
    /// so nothing is heard after this either.
    ///
    /// # Errors
    ///
    /// Says why the others can't be told.
    pub fn shutdown(&self, _: Shutdown) -> io::Result<()> {
        drop(lock(&self.0.pipe).take());
        // SAFETY: the event is open for as long as there is a copy.
        unsafe { SetEvent(raw(&self.0.hung_up)) }.map_err(|error| wrong(&error))
    }

    fn pipe(&self) -> Option<Arc<OwnedHandle>> {
        lock(&self.0.pipe).clone()
    }
}

impl Read for Line {
    fn read(&mut self, into: &mut [u8]) -> io::Result<usize> {
        let Some(pipe) = self.pipe().filter(|_| !into.is_empty()) else {
            return Ok(0);
        };
        let most = *lock(&self.0.most);
        let begin = |work| {
            // SAFETY: `wait` doesn't return before Windows is done with both
            // the room for the bytes and the work.
            unsafe { ReadFile(raw(&*pipe), Some(into), None, Some(work)) }
        };
        match wait(&pipe, Some(&self.0.hung_up), most, begin)? {
            End::Done(count) => Ok(count as usize),
            End::Left | End::HungUp => Ok(0),
            End::TooLong => Err(io::ErrorKind::TimedOut.into()),
        }
    }
}

impl Write for Line {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let gone = || io::Error::from(io::ErrorKind::BrokenPipe);
        let pipe = self.pipe().ok_or_else(gone)?;
        if bytes.is_empty() {
            return Ok(0);
        }
        // What can be written at once has to be counted in 32 bits.
        let bytes = &bytes[..bytes.len().min(1 << 30)];
        let begin = |work| {
            // SAFETY: as when it reads.
            unsafe { WriteFile(raw(&*pipe), Some(bytes), None, Some(work)) }
        };
        match wait(&pipe, Some(&self.0.hung_up), None, begin)? {
            End::Done(count) => Ok(count as usize),
            End::Left | End::HungUp | End::TooLong => Err(gone()),
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        // What was written is with the other side, or on its way there.
        Ok(())
    }
}

/// Lets others come in.
#[derive(Debug)]
pub struct Listener {
    path: PathBuf,
    /// Where the next one comes in. There always is a place, so nobody finds
    /// the door missing while another walks through it.
    next: Mutex<Option<OwnedHandle>>,
}

impl Listener {
    /// Makes the pipe. It can't be there already, even if it is the user's.
    ///
    /// # Errors
    ///
    /// Says why there can't be one, such as when there is one already.
    pub fn bind(path: &Path) -> io::Result<Self> {
        let since = Instant::now();
        let next = loop {
            match place(path, true) {
                // The last one may still be putting its things away.
                Err(error)
                    if error.raw_os_error() == Some(ERROR_ACCESS_DENIED.0.cast_signed())
                        && since.elapsed() < TO_GO =>
                {
                    thread::sleep(A_MOMENT);
                }
                done => break done?,
            }
        };
        Ok(Self {
            path: path.to_owned(),
            next: Mutex::new(Some(next)),
        })
    }

    /// Waits for the next one who comes in.
    ///
    /// # Errors
    ///
    /// Says why nobody can come in just now.
    pub fn accept(&self) -> io::Result<Line> {
        let mut next = lock(&self.next);
        let own = match next.take() {
            Some(own) => own,
            None => place(&self.path, false)?,
        };
        let begin = |work| {
            // SAFETY: `wait` doesn't return before Windows is done with it.
            unsafe { ConnectNamedPipe(raw(&own), Some(work)) }
        };
        // Whoever has left again already is somebody who says nothing.
        wait(&own, None, None, begin)?;
        // When there can't be another now, there may be the next time.
        *next = place(&self.path, false).ok();
        drop(next);
        Line::on(own)
    }
}

#[cfg(test)]
#[path = "pipe_tests.rs"]
mod tests;
