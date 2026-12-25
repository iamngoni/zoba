//
//  Zoba
//  linux.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Starts the app on Linux, or a Zoba without a window where there is none.

use std::{
    env, fs, io,
    os::unix::{fs::MetadataExt as _, process::CommandExt as _},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread,
};

use zoba_engine::Places;
use zoba_linux::{Named, own_image};

use super::serve;

/// What the app's program is called.
const APP: &str = "zoba-app";

/// The app beside a program, or one that is installed.
fn app(program: &Path, folders: &[PathBuf]) -> Option<PathBuf> {
    let beside = program.parent().map(Path::to_owned);
    let mut all = beside.iter().chain(folders).map(|folder| folder.join(APP));
    all.find(|path| path.is_file())
}

/// What an app has to know of the desktop somebody uses, apart from what
/// everybody knows.
type Screen = Vec<(String, String)>;

/// What says where windows go.
const WINDOWS: [&str; 2] = ["WAYLAND_DISPLAY", "DISPLAY"];
/// What an app needs besides that.
const DESKTOP: [&str; 6] = [
    "XAUTHORITY",
    "XDG_RUNTIME_DIR",
    "XDG_SESSION_TYPE",
    "XDG_CURRENT_DESKTOP",
    "XDG_DATA_DIRS",
    "DBUS_SESSION_BUS_ADDRESS",
];

/// The desktop somebody uses, or `None` when there is none. Agents often keep it
/// from what they start, and a terminal can outlive the one it was opened on, but
/// the system knows.
fn screen() -> Option<Screen> {
    if Named::here().find().is_ok() {
        return Some(Screen::new());
    }
    let user = fs::metadata("/proc/self").ok()?.uid();
    let run = env::var_os("XDG_RUNTIME_DIR").unwrap_or_else(|| format!("/run/user/{user}").into());
    let said = Command::new("systemctl")
        .args(["--user", "show-environment"])
        .env("XDG_RUNTIME_DIR", run)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    let screen = screen_in(&String::from_utf8_lossy(&said.stdout))?;
    let of = |name: &str| {
        let own = screen.iter().find(|(own, _)| own == name);
        own.map(|(_, own)| own.into())
    };
    Named::elsewhere(of).find().is_ok().then_some(screen)
}

/// The same from what the system says: a variable on each line.
fn screen_in(said: &str) -> Option<Screen> {
    let is_wanted = |name: &str| WINDOWS.contains(&name) || DESKTOP.contains(&name);
    let all: Screen = said
        .lines()
        .filter_map(|line| line.split_once('='))
        // It writes unusual ones for a shell, and none of these is.
        .filter(|(name, own)| is_wanted(name) && !own.is_empty() && !own.starts_with("$'"))
        .map(|(name, own)| (name.to_owned(), own.to_owned()))
        .collect();
    let has_windows = all.iter().any(|(name, _)| WINDOWS.contains(&name.as_str()));
    has_windows.then_some(all)
}

/// What there is to start Zoba with.
#[derive(Debug, Clone)]
pub(crate) struct Start {
    /// This program.
    program: PathBuf,
    app: Option<PathBuf>,
    /// Finds the desktop to open it on.
    screen: fn() -> Option<Screen>,
}

impl Start {
    pub(crate) fn here() -> io::Result<Self> {
        if let Some(image) = own_image() {
            return Ok(Self::of(image));
        }
        let program = fs::canonicalize(env::current_exe()?)?;
        let path = env::var_os("PATH").unwrap_or_default();
        let folders: Vec<_> = env::split_paths(&path).collect();
        Ok(Self {
            app: app(&program, &folders),
            program,
            screen,
        })
    }

    /// An `AppImage` is the app, and the command when it is given one's words.
    /// The folder it opened for this program closes behind it, so what goes on
    /// after that comes out of the file again.
    fn of(image: PathBuf) -> Self {
        Self {
            app: Some(image.clone()),
            program: image,
            screen,
        }
    }

    /// Never starts the app, which knows nothing of another home.
    #[must_use]
    pub(crate) fn without_app(self) -> Self {
        Self { app: None, ..self }
    }

    /// Starts Zoba for an agent, out of the way: whatever the user is busy
    /// with stays in front. Without the app, or a desktop to open it on, one that
    /// has no window does the work.
    pub(crate) fn behind(&self, places: &Places) -> io::Result<()> {
        let Some((app, screen)) = self.app.as_ref().zip((self.screen)()) else {
            return serve(&self.program, places);
        };
        run(Command::new(app).arg("--behind").envs(screen))
    }

    /// Opens designs in the window, in front of everything.
    pub(crate) fn open(&self, designs: &[PathBuf]) -> io::Result<()> {
        let app = self.app.as_ref().ok_or_else(|| {
            io::Error::other("Zoba's app isn't installed. Its program is zoba-app")
        })?;
        let screen =
            (self.screen)().ok_or_else(|| io::Error::other("There is no desktop to open it on"))?;
        run(Command::new(app).args(designs).envs(screen))
    }
}

/// Starts a program that goes on when this one is gone.
fn run(command: &mut Command) -> io::Result<()> {
    apart(command);
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    // Somebody has to take note when it ends.
    thread::Builder::new().spawn(move || child.wait())?;
    Ok(())
}

/// Has a program go on when whoever started it is stopped.
pub(super) fn apart(command: &mut Command) {
    command.process_group(0);
}

#[cfg(test)]
#[path = "linux_tests.rs"]
mod tests;
