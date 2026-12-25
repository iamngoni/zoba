//
//  Zoba
//  screen.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Which screen a window can open on.
//!
//! What a program is started with only names screens. A terminal that was left
//! open, or a connection from elsewhere that ended, names one that is gone. So
//! whoever is named is asked before GPUI is, which stops the program when nobody
//! answers.

use std::{
    env,
    error::Error,
    ffi::{OsStr, OsString},
    fmt,
    os::unix::net::UnixStream,
    path::Path,
    sync::mpsc,
    thread,
    time::Duration,
};

use wayland_client::{
    Connection, Dispatch, QueueHandle,
    globals::{GlobalListContents, registry_queue_init},
    protocol::wl_registry::{self, WlRegistry},
};
use x11rb::{connection::RequestConnection as _, errors::ConnectError};

/// How long a screen gets to answer. One that works takes a few milliseconds.
const PATIENCE: Duration = Duration::from_secs(3);
/// What GPUI can't do without on Wayland, and the oldest version it takes.
const ON_WAYLAND: [(&str, u32); 4] = [
    ("wl_compositor", 3),
    ("wl_seat", 5),
    ("wl_shm", 1),
    ("xdg_wm_base", 1),
];
/// The same on X11.
const ON_X11: [&str; 2] = ["XInputExtension", "XKEYBOARD"];

/// What a window can open on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    /// The one `WAYLAND_DISPLAY` names.
    Wayland,
    /// The one `DISPLAY` names.
    X11,
}

/// Where a program is told that windows go.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Named {
    wayland: Option<OsString>,
    x11: Option<OsString>,
    /// Where the sockets of Wayland are.
    run: Option<OsString>,
    /// Whether these are of a desktop this program wasn't started on. X11 can
    /// turn it away then, and still let in who has the key to it.
    is_elsewhere: bool,
}

impl Named {
    /// What this program was started with.
    #[must_use]
    pub fn here() -> Self {
        Self::read(|name| env::var_os(name))
    }

    /// What another desktop starts programs with.
    pub fn elsewhere(of: impl Fn(&str) -> Option<OsString>) -> Self {
        Self {
            is_elsewhere: true,
            ..Self::read(of)
        }
    }

    fn read(of: impl Fn(&str) -> Option<OsString>) -> Self {
        // One that is empty says as much as none.
        let of = |name| of(name).filter(|own| !own.is_empty());
        Self {
            wayland: of("WAYLAND_DISPLAY"),
            x11: of("DISPLAY"),
            run: of("XDG_RUNTIME_DIR"),
            is_elsewhere: false,
        }
    }

    /// The one that works: Wayland, or else X11.
    ///
    /// # Errors
    ///
    /// When none is named, or nothing that a window can open on answers.
    pub fn find(&self) -> Result<Screen, NoScreen> {
        let own = self.clone();
        let wayland = move || own.wayland_answers();
        let own = self.clone();
        let x11 = move || own.x11_answers();
        self.choose(|| in_time(PATIENCE, wayland), || in_time(PATIENCE, x11))
    }

    fn choose(
        &self,
        wayland: impl FnOnce() -> bool,
        x11: impl FnOnce() -> bool,
    ) -> Result<Screen, NoScreen> {
        if self.wayland.is_some() && wayland() {
            return Ok(Screen::Wayland);
        }
        if self.x11.is_some() && x11() {
            return Ok(Screen::X11);
        }
        Err(NoScreen {
            wayland: self.wayland.clone(),
            x11: self.x11.clone(),
        })
    }

    fn wayland_answers(&self) -> bool {
        let Some(name) = self.wayland.as_deref().map(Path::new) else {
            return false;
        };
        let run = self.run.as_deref().map(Path::new);
        let Some(path) = run.map(|run| run.join(name)).or_else(|| {
            // This needs no folder.
            name.is_absolute().then(|| name.to_owned())
        }) else {
            return false;
        };
        let Some(line) = UnixStream::connect(path)
            .ok()
            .and_then(|line| Connection::from_socket(line).ok())
        else {
            return false;
        };
        registry_queue_init::<Asked>(&line).is_ok_and(|(there, _)| {
            there.contents().with_list(|all| {
                ON_WAYLAND.iter().all(|(name, least)| {
                    all.iter()
                        .any(|one| one.interface == *name && one.version >= *least)
                })
            })
        })
    }

    fn x11_answers(&self) -> bool {
        let Some(name) = self.x11.as_deref().and_then(OsStr::to_str) else {
            return false;
        };
        // For a path where nobody answers, this would try the first screen of the
        // computer, and GPUI wouldn't.
        let path = name.strip_prefix("unix:").unwrap_or(name);
        if path.starts_with('/') && UnixStream::connect(path).is_err() {
            return false;
        }
        match x11rb::connect(Some(name)) {
            Ok((line, _)) => ON_X11
                .iter()
                .all(|name| matches!(line.extension_information(name), Ok(Some(_)))),
            Err(ConnectError::SetupAuthenticate(_) | ConnectError::SetupFailed(_)) => {
                self.is_elsewhere
            }
            Err(_) => false,
        }
    }
}

/// Asks something that may never answer.
fn in_time(patience: Duration, ask: impl FnOnce() -> bool + Send + 'static) -> bool {
    let (tell, told) = mpsc::channel();
    let asked = thread::Builder::new().spawn(move || {
        // Nobody may be waiting any more.
        let _ = tell.send(ask());
    });
    asked.is_ok() && told.recv_timeout(patience).unwrap_or(false)
}

/// Who asks Wayland what it has. What it tells later is of no use.
struct Asked;

impl Dispatch<WlRegistry, GlobalListContents> for Asked {
    fn event(
        _: &mut Self,
        _: &WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

/// There is nothing to open a window on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoScreen {
    wayland: Option<OsString>,
    x11: Option<OsString>,
}

impl fmt::Display for NoScreen {
    fn fmt(&self, to: &mut fmt::Formatter<'_>) -> fmt::Result {
        let named = |name: &str, own: &Option<OsString>| {
            let own = own.as_deref()?.to_string_lossy();
            Some(format!("{name}={own}"))
        };
        let all = [
            named("WAYLAND_DISPLAY", &self.wayland),
            named("DISPLAY", &self.x11),
        ];
        let all: Vec<_> = all.into_iter().flatten().collect();
        if all.is_empty() {
            return to.write_str("neither WAYLAND_DISPLAY nor DISPLAY says where");
        }
        write!(
            to,
            "no screen that it can use answers at {}",
            all.join(" or ")
        )
    }
}

impl Error for NoScreen {}

#[cfg(test)]
#[path = "screen_tests.rs"]
mod tests;
