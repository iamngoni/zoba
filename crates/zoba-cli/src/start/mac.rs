//
//  Zoba
//  mac.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Starts Zoba.app, or a Zoba without a window where there is none.

use std::{
    env, fs, io,
    os::unix::process::CommandExt as _,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

use zoba_engine::Places;

use super::serve;

/// The app that a program belongs to, or one that is installed.
fn app(program: &Path, homes: &[PathBuf]) -> Option<PathBuf> {
    let own = program.ancestors();
    let mut own = own.filter(|path| path.extension().is_some_and(|ending| ending == "app"));
    let installed = homes.iter().map(|home| home.join("Applications/Zoba.app"));
    own.next()
        .map(Path::to_owned)
        .or_else(|| installed.into_iter().find(|app| app.is_dir()))
}

/// What there is to start Zoba with.
#[derive(Debug, Clone)]
pub(crate) struct Start {
    /// This program.
    program: PathBuf,
    app: Option<PathBuf>,
    /// The Mac's own way to open things.
    opener: PathBuf,
}

impl Start {
    pub(crate) fn here() -> io::Result<Self> {
        let program = fs::canonicalize(env::current_exe()?)?;
        let homes: Vec<_> = env::home_dir().into_iter().chain(["/".into()]).collect();
        Ok(Self {
            app: app(&program, &homes),
            program,
            opener: "/usr/bin/open".into(),
        })
    }

    /// Never starts the app, which knows nothing of another home.
    #[must_use]
    pub(crate) fn without_app(self) -> Self {
        Self { app: None, ..self }
    }

    /// Starts Zoba for an agent, out of the way: the window stays hidden, and
    /// whatever the user is busy with stays in front. Without the app, one
    /// that has no window does the work.
    pub(crate) fn behind(&self, places: &Places) -> io::Result<()> {
        let Some(app) = &self.app else {
            return serve(&self.program, places);
        };
        // The app opens its window behind the others only when it is told to.
        let mut open = Command::new(&self.opener);
        open.args(["-g", "-j"]).arg(app);
        finish(open.args(["--args", "--behind"]))
    }

    /// Opens designs in the window, in front of everything.
    pub(crate) fn open(&self, designs: &[PathBuf]) -> io::Result<()> {
        let app = self.app.as_ref().ok_or_else(|| {
            io::Error::other("Zoba.app isn't installed. Put it in the Applications folder")
        })?;
        let mut open = Command::new(&self.opener);
        finish(open.arg("-a").arg(app).args(designs))
    }
}

fn finish(command: &mut Command) -> io::Result<()> {
    let done = command.stdin(Stdio::null()).output()?;
    if done.status.success() {
        return Ok(());
    }
    let why = String::from_utf8_lossy(&done.stderr);
    Err(io::Error::other(why.trim().to_owned()))
}

/// Has a program go on when whoever started it is stopped.
pub(super) fn apart(command: &mut Command) {
    command.process_group(0);
}

#[cfg(test)]
#[path = "mac_tests.rs"]
mod tests;
