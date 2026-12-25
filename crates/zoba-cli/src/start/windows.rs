//
//  Zoba
//  windows.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Starts the app on Windows, or a Zoba without a window where there is none.

use std::{
    env, io,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

use zoba_engine::Places;
use zoba_windows::{Folder, folder};

use super::serve;

/// What the app's program is called. `Zoba` would be the same file as `zoba`.
const APP: &str = "zoba-app";

/// The app beside a program, or one that is installed.
fn app(program: &Path, folders: &[PathBuf]) -> Option<PathBuf> {
    let beside = program.parent().map(Path::to_owned);
    let all: Vec<_> = beside.into_iter().chain(folders.iter().cloned()).collect();
    zoba_windows::find(APP, &all)
}

/// Where apps are that somebody installed only for themselves.
fn installed() -> Option<PathBuf> {
    let own = folder(Folder::LocalAppData).ok()?;
    Some(own.join(r"Programs\Zoba"))
}

/// What there is to start Zoba with.
#[derive(Debug, Clone)]
pub(crate) struct Start {
    /// This program.
    program: PathBuf,
    app: Option<PathBuf>,
}

impl Start {
    pub(crate) fn here() -> io::Result<Self> {
        let program = zoba_engine::real(&env::current_exe()?)?;
        let path = env::var_os("PATH").unwrap_or_default();
        let folders: Vec<_> = installed()
            .into_iter()
            .chain(env::split_paths(&path))
            .collect();
        Ok(Self {
            app: app(&program, &folders),
            program,
        })
    }

    /// Never starts the app, which knows nothing of another home.
    #[must_use]
    pub(crate) fn without_app(self) -> Self {
        Self { app: None, ..self }
    }

    /// Starts Zoba for an agent, out of the way: whatever the user is busy
    /// with stays in front. Without the app, one that has no window does the
    /// work.
    pub(crate) fn behind(&self, places: &Places) -> io::Result<()> {
        let Some(app) = &self.app else {
            return serve(&self.program, places);
        };
        run(Command::new(app).arg("--behind"))
    }

    /// Opens designs in the window, in front of everything.
    pub(crate) fn open(&self, designs: &[PathBuf]) -> io::Result<()> {
        let app = self.app.as_ref().ok_or_else(|| {
            io::Error::other("Zoba's app isn't installed. Its program is zoba-app.exe")
        })?;
        zoba_windows::let_in_front();
        run(Command::new(app).args(designs))
    }
}

/// Starts a program that goes on when this one is gone.
fn run(command: &mut Command) -> io::Result<()> {
    apart(command);
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    Ok(())
}

/// Has a program go on when whoever started it is stopped.
pub(super) fn apart(command: &mut Command) {
    zoba_windows::apart(command);
}

#[cfg(test)]
#[path = "windows_tests.rs"]
mod tests;
