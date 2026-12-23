//
//  Zoba
//  error.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What can go wrong with a script, in words that help whoever wrote it.

use std::{fmt, time::Duration};

use thiserror::Error;

/// Why a script gave nothing.
#[derive(Clone, Debug, Error, PartialEq, Eq)]
pub struct ScriptError {
    /// What sort of mistake it is.
    pub kind: ScriptErrorKind,
    /// What happened.
    pub message: String,
    /// The line of the script it happened on, counting from 1.
    pub line: Option<usize>,
}

/// The sorts of mistakes a script can make.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScriptErrorKind {
    /// Its first comment, which says what it takes, can't be understood.
    Header,
    /// It isn't JavaScript.
    Syntax,
    /// It threw something.
    Threw,
    /// It ran for too long.
    Time,
    /// It used too much memory.
    Memory,
    /// What it gave back isn't layers.
    Layers,
    /// Scripts draw each other without end.
    Depth,
    /// JavaScript couldn't be started.
    Engine,
}

impl ScriptError {
    pub(crate) fn new(kind: ScriptErrorKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
            line: None,
        }
    }

    pub(crate) const fn on(mut self, line: Option<usize>) -> Self {
        self.line = line;
        self
    }

    pub(crate) fn late(limit: Duration) -> Self {
        let seconds = limit.as_secs_f64();
        let is_one = limit == Duration::from_secs(1);
        let unit = if is_one { "second" } else { "seconds" };
        Self::new(
            ScriptErrorKind::Time,
            format!("It was stopped because it ran for more than {seconds} {unit}"),
        )
    }

    pub(crate) fn heavy(limit: usize) -> Self {
        Self::new(
            ScriptErrorKind::Memory,
            format!(
                "It was stopped because it used more than {} MB of memory",
                limit >> 20
            ),
        )
    }

    pub(crate) fn engine(error: impl fmt::Display) -> Self {
        Self::new(
            ScriptErrorKind::Engine,
            format!("JavaScript couldn't be started: {error}"),
        )
    }
}

impl fmt::Display for ScriptError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)?;
        self.line.map_or(Ok(()), |line| write!(f, " (line {line})"))
    }
}
