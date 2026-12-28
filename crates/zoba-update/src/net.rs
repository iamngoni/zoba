//
//  Zoba
//  net.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Fetches from where releases are published.
//!
//! What the other side learns is that somebody at this address on the internet
//! asks for the newest Zoba, and nothing about who that is or what they draw.

use std::{
    fs::{self, File, OpenOptions},
    io::{self, Read as _, Write as _},
    ops::ControlFlow,
    path::Path,
    thread,
    time::{Duration, Instant},
};

use sha2::{Digest as _, Sha256};
use ureq::{Agent, Body, http::Response};

use crate::{CantUpdate, Version, list::Sum};

/// The name of the list of a release. Its signature has the same, with `.sig`.
const LIST: &str = "SHA256SUMS";

/// How long the other side may be silent.
const SILENCE: Duration = Duration::from_secs(30);

/// How often something is tried in a row without any progress.
const TURNS: u32 = 6;

/// How large a list can be, in bytes.
const MOST_IN_A_LIST: u64 = 64 << 10;

/// How large a file can be, in bytes. No release comes near it.
const MOST: u64 = 512 << 20;

/// How far a file has come.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Progress {
    /// How many bytes are here.
    pub here: u64,
    /// How many there are, if the other side says so.
    pub all: Option<u64>,
}

impl Progress {
    /// How much of it is here, in percent, when it is known how much there is.
    #[must_use]
    pub fn percent(self) -> Option<u8> {
        let all = u128::from(self.all?.max(1));
        let here = u128::from(self.here).min(all);
        u8::try_from(here * 100 / all).ok()
    }
}

/// Hears how far a file has come, and says whether to go on.
pub type Tell<'a> = dyn FnMut(Progress) -> ControlFlow<()> + 'a;

/// Where releases are published.
#[derive(Clone, Debug)]
pub(crate) struct Releases {
    agent: Agent,
    /// The address, without a slash at the end.
    at: String,
    /// How long to wait after so many turns without progress.
    pause: fn(u32) -> Duration,
}

impl Releases {
    pub(crate) fn new(at: &str) -> Self {
        Self::with(at, SILENCE, pause)
    }

    pub(crate) fn with(at: &str, silence: Duration, pause: fn(u32) -> Duration) -> Self {
        let config = Agent::config_builder()
            // Only while Zoba's makers try all of this out is it another one.
            .https_only(!at.starts_with("http://"))
            .max_redirects(6)
            .http_status_as_error(false)
            .accept_encoding("identity")
            .timeout_connect(Some(silence.min(Duration::from_secs(15))))
            .timeout_per_read(Some(silence))
            .timeout_per_write(Some(silence))
            .build();
        Self {
            agent: config.new_agent(),
            at: at.to_owned(),
            pause,
        }
    }

    /// The list of the newest release, to the byte, and its signature.
    pub(crate) fn newest(&self) -> Result<(Vec<u8>, String), CantUpdate> {
        let list = self.short(LIST)?;
        let signature = match self.short(&format!("{LIST}.sig")) {
            Err(CantUpdate::Refused(404)) => return Err(CantUpdate::NotSigned),
            other => other?,
        };
        Ok((list, String::from_utf8_lossy(&signature).into_owned()))
    }

    /// A short file of the newest release.
    fn short(&self, name: &str) -> Result<Vec<u8>, CantUpdate> {
        let address = format!("{}/latest/download/{name}", self.at);
        let mut turn = 0;
        loop {
            let error = match self.read(&address) {
                Err(error) if error.is_passing() => error,
                done => return done,
            };
            turn += 1;
            // Whoever asks may be waiting for it.
            if turn == TURNS / 2 {
                return Err(error);
            }
            thread::sleep((self.pause)(turn));
        }
    }

    /// Reads a short file of a release, when it is the one with this sum. This is
    /// for what nobody has to wait for, so it is only tried once.
    pub(crate) fn glance(
        &self,
        version: Version,
        (name, sum): (&str, Sum),
    ) -> Result<Vec<u8>, CantUpdate> {
        let bytes = self.read(&format!("{}/download/v{version}/{name}", self.at))?;
        if Sum::of(&bytes) == sum {
            Ok(bytes)
        } else {
            Err(CantUpdate::Damaged)
        }
    }

    fn read(&self, address: &str) -> Result<Vec<u8>, CantUpdate> {
        let mut answer = self.agent.get(address).call()?;
        match answer.status().as_u16() {
            200 => {
                let body = answer.body_mut().with_config().limit(MOST_IN_A_LIST);
                Ok(body.read_to_vec()?)
            }
            other => Err(CantUpdate::Refused(other)),
        }
    }

    /// Fetches a file of a release, and makes sure that it is the one with this
    /// sum. What is there of it already isn't fetched again, also when that was
    /// days ago.
    pub(crate) fn file(
        &self,
        version: Version,
        (name, sum): (&str, Sum),
        to: &Path,
        tell: &mut Tell<'_>,
    ) -> Result<(), CantUpdate> {
        if sum_of(to).is_ok_and(|own| own == sum) {
            return Ok(());
        }
        let address = format!("{}/download/v{version}/{name}", self.at);
        let part = to.with_added_extension("part");
        // The part that is here from before may belong to something else.
        let mut is_from_before = part.exists();
        let mut turn = 0;
        loop {
            let before = length(&part);
            match self.go_on(&address, &part, tell) {
                Ok(()) if sum_of(&part)? == sum => return Ok(fs::rename(&part, to)?),
                Ok(()) => {
                    fs::remove_file(&part)?;
                    if !is_from_before {
                        return Err(CantUpdate::Damaged);
                    }
                    is_from_before = false;
                }
                Err(error) if error.is_passing() => {
                    let here = length(&part);
                    turn = if here > before { 1 } else { turn + 1 };
                    if turn > TURNS {
                        return Err(error);
                    }
                    self.wait(turn, here, tell)?;
                }
                Err(error) => return Err(error),
            }
        }
    }

    /// Fetches what a part doesn't have. What arrives before something goes
    /// wrong stays in it.
    fn go_on(&self, address: &str, part: &Path, tell: &mut Tell<'_>) -> Result<(), CantUpdate> {
        let mut here = length(part);
        let mut ask = self.agent.get(address);
        if here > 0 {
            ask = ask.header("Range", format!("bytes={here}-"));
        }
        let answer = ask.call()?;
        let all = match answer.status().as_u16() {
            200 => {
                here = 0;
                header(&answer, "content-length").and_then(|all| all.parse().ok())
            }
            206 => match range(header(&answer, "content-range")) {
                Some((from, all)) if from == here => all,
                // It is another part than the one that was asked for.
                _ => {
                    fs::remove_file(part)?;
                    return Err(CantUpdate::Unreachable("it sent another part".to_owned()));
                }
            },
            // Nothing comes after what is here.
            416 => return Ok(()),
            other => return Err(CantUpdate::Refused(other)),
        };
        let mut to = OpenOptions::new()
            .create(true)
            .append(here > 0)
            .write(true)
            .truncate(here == 0)
            .open(part)?;
        let mut from = answer.into_body().into_reader();
        let mut some = vec![0; 64 << 10];
        loop {
            if all.unwrap_or(here) > MOST {
                return Err(CantUpdate::Damaged);
            }
            if tell(Progress { here, all }).is_break() {
                return Err(CantUpdate::Stopped);
            }
            let count = from
                .read(&mut some)
                .map_err(|error| CantUpdate::Unreachable(error.to_string()))?;
            if count == 0 {
                break;
            }
            to.write_all(&some[..count])?;
            here += count as u64;
        }
        if all.is_some_and(|all| here < all) {
            return Err(CantUpdate::Unreachable("it stopped halfway".to_owned()));
        }
        Ok(())
    }

    /// Waits for the next turn, unless somebody says that there is none.
    fn wait(&self, turn: u32, here: u64, tell: &mut Tell<'_>) -> Result<(), CantUpdate> {
        let until = Instant::now() + (self.pause)(turn);
        loop {
            if tell(Progress { here, all: None }).is_break() {
                return Err(CantUpdate::Stopped);
            }
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Ok(());
            }
            thread::sleep(left.min(Duration::from_millis(250)));
        }
    }
}

/// How long to wait after so many turns without progress. All of them together
/// are about a minute.
const fn pause(turn: u32) -> Duration {
    Duration::from_secs(match turn {
        0 | 1 => 1,
        2 => 3,
        3 => 8,
        _ => 16,
    })
}

fn header<'a>(answer: &'a Response<Body>, name: &str) -> Option<&'a str> {
    answer.headers().get(name)?.to_str().ok()
}

/// Where a part starts and how much there is in all, from `bytes 5-9/10`.
fn range(text: Option<&str>) -> Option<(u64, Option<u64>)> {
    let (part, all) = text?.strip_prefix("bytes ")?.split_once('/')?;
    let (from, _) = part.split_once('-')?;
    Some((from.parse().ok()?, all.parse().ok()))
}

/// How many bytes a file has. One that isn't there has none.
fn length(path: &Path) -> u64 {
    fs::metadata(path).map_or(0, |own| own.len())
}

/// What the bytes of a file add up to.
pub(crate) fn sum_of(path: &Path) -> io::Result<Sum> {
    let mut sum = Sha256::new();
    let mut from = File::open(path)?;
    let mut some = vec![0; 256 << 10];
    loop {
        let count = from.read(&mut some)?;
        if count == 0 {
            return Ok(Sum(sum.finalize().into()));
        }
        sum.update(&some[..count]);
    }
}

#[cfg(test)]
#[path = "net_tests.rs"]
mod tests;
