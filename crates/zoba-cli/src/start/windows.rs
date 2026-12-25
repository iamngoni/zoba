//
//  Zoba
//  windows.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Starts Zoba on Windows. Zoba can't find its app there yet, so one without a window does the work.

use std::{env, io, path::PathBuf, process::Command};

use zoba_engine::Places;

use super::serve;

/// What there is to start Zoba with.
#[derive(Debug, Clone)]
pub(crate) struct Start {
    /// This program.
    program: PathBuf,
}

impl Start {
    pub(crate) fn here() -> io::Result<Self> {
        Ok(Self {
            program: env::current_exe()?,
        })
    }

    /// Never starts the app, which knows nothing of another home.
    #[must_use]
    pub(crate) fn without_app(self) -> Self {
        self
    }

    /// Starts Zoba for an agent, out of the way.
    pub(crate) fn behind(&self, places: &Places) -> io::Result<()> {
        serve(&self.program, places)
    }

    /// Opens designs in the window, in front of everything.
    #[expect(clippy::unused_self, reason = "it knows the app elsewhere")]
    pub(crate) fn open(&self, _: &[PathBuf]) -> io::Result<()> {
        Err(io::Error::other(
            "Zoba can't open its window on Windows yet",
        ))
    }
}

/// Has a program go on when whoever started it is stopped.
pub(super) const fn apart(_: &mut Command) {}
