//
//  Zoba
//  wire.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What Zoba and an agent's side say to each other.
//!
//! An agent's side comes in through a socket, says who it is, and is
//! welcomed. From then on it makes calls. Zoba says when it begins with one,
//! and answers when it is done, so a quick one can overtake a slow one.
//! Everything is a line of JSON.

use std::{
    io::{self, BufRead, Write},
    path::PathBuf,
};

use base64::{Engine as _, engine::general_purpose::STANDARD};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use zoba_file::JsonMap;

use crate::{Part, Reply};

/// The version of the way they talk. It only changes when an older Zoba
/// wouldn't understand a newer one any more.
pub(crate) const VERSION: u32 = 1;

/// Which Zoba this is.
pub(crate) const RELEASE: &str = env!("CARGO_PKG_VERSION");

/// Who comes in.
#[derive(Debug, Default, Serialize, Deserialize)]
pub(crate) struct Hello {
    /// The version of the way they talk.
    pub zoba: u32,
    /// Which Zoba its side is from.
    pub release: String,
    /// What people see, such as "Claude".
    pub name: String,
    /// The folder it works in.
    pub folder: Option<PathBuf>,
    /// Whether it only comes to ask Zoba to stop, because the window opens
    /// and takes over. One that has a window goes on.
    #[serde(default)]
    pub stop: bool,
    /// Designs to open in the window. Another Zoba that was started with them
    /// hands them over and goes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub open: Option<Vec<PathBuf>>,
}

/// Lets somebody in.
#[derive(Debug, Default, Serialize, Deserialize)]
pub(crate) struct Welcome {
    /// The version of the way they talk.
    pub zoba: u32,
    /// Which Zoba is running.
    pub release: String,
    /// Whether there is a window that opens what was handed over.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub opened: bool,
    /// Whether it has a window at all.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub window: bool,
}

/// Asks for a tool to be used.
#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct Call {
    /// Its number. What is said about it has the same.
    pub id: u64,
    pub tool: String,
    pub args: JsonMap,
}

/// What Zoba says about a call, which is meant by its number.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Word {
    /// It was heard, and from now on it is worked on. A connection that is
    /// cut before this means that nothing was done.
    Begun(u64),
    /// Nothing will be done, because Zoba is about to stop.
    Closing(u64),
    /// This came of it.
    Done(u64, Answer),
}

/// What came of a call: a [`Reply`] on its way to an agent.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Answer {
    /// Words and pictures, in order.
    pub parts: Vec<Said>,
    /// Whether the tool couldn't do what was asked.
    #[serde(default)]
    pub is_error: bool,
}

/// A part of an answer.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Said {
    /// Words.
    Text(String),
    /// A picture.
    Picture {
        /// The file, as base64. Agents get it that way too.
        data: String,
        /// What kind of file it is.
        mime: String,
    },
}

impl Word {
    pub const fn id(&self) -> u64 {
        match self {
            Self::Begun(id) | Self::Closing(id) | Self::Done(id, _) => *id,
        }
    }
}

impl From<Reply> for Answer {
    fn from(reply: Reply) -> Self {
        let parts = reply.parts.into_iter().map(|part| match part {
            Part::Text(text) => Said::Text(text),
            Part::Picture { data, mime, .. } => Said::Picture {
                data: STANDARD.encode(data),
                mime: mime.to_owned(),
            },
        });
        Self {
            parts: parts.collect(),
            is_error: reply.is_error,
        }
    }
}

/// Whether another Zoba is older than this one, by which release it is.
pub(crate) fn is_older(release: &str) -> bool {
    let numbers = |release: &str| -> Vec<u32> {
        let parts = release.split('.');
        parts.map(|part| part.parse().unwrap_or(0)).collect()
    };
    numbers(release) < numbers(RELEASE)
}

/// Says one thing.
pub(crate) fn say(to: &mut impl Write, what: &impl Serialize) -> io::Result<()> {
    let mut line = serde_json::to_vec(what)?;
    line.push(b'\n');
    to.write_all(&line)?;
    to.flush()
}

/// Waits for the other side to say something. `None` when it has gone.
pub(crate) fn hear<T: DeserializeOwned>(from: &mut impl BufRead) -> io::Result<Option<T>> {
    let mut line = Vec::new();
    from.read_until(b'\n', &mut line)?;
    // What it was saying when it went makes no sense.
    if line.pop() != Some(b'\n') {
        return Ok(None);
    }
    Ok(Some(serde_json::from_slice(&line)?))
}

/// Whether this is what happens when Zoba isn't running, or is about to stop.
pub(crate) fn is_away(error: &io::Error) -> bool {
    use io::ErrorKind::{BrokenPipe, ConnectionRefused, ConnectionReset, NotFound, UnexpectedEof};
    let kinds = [
        NotFound,
        ConnectionRefused,
        ConnectionReset,
        BrokenPipe,
        UnexpectedEof,
    ];
    kinds.contains(&error.kind())
}

#[cfg(test)]
#[path = "wire_tests.rs"]
mod tests;
