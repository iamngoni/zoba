//
//  Zoba
//  net.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Fetches things from the web.
//!
//! What the other side learns is which address is wanted, and nothing about
//! Zoba, the design or whose it is.

use std::{
    collections::{HashMap, VecDeque},
    fmt, io,
    net::IpAddr,
    sync::{Arc, Mutex, PoisonError},
    thread,
    time::{Duration, Instant},
};

use base64::{Engine as _, engine::general_purpose::STANDARD as BASE64};
use thiserror::Error;
use ureq::{
    Agent,
    config::Config,
    http::Uri,
    unversioned::{
        resolver::{DefaultResolver, ResolvedSocketAddrs, Resolver},
        transport::{DefaultConnector, NextTimeout},
    },
};

/// Why something couldn't be fetched.
#[derive(Debug, Error)]
pub enum CantFetch {
    /// It isn't an address, or not one that may be used here.
    #[error("{0} isn't an address on the web")]
    NotAnAddress(String),
    /// The other side says no, with the number of its answer.
    #[error("{0} answered with {1}")]
    Refused(String, u16),
    /// It is larger than anybody needs.
    #[error("what is at {0} is larger than {1} MB")]
    TooLarge(String, u64),
    /// There may be no network, or the other side doesn't answer.
    #[error("{0} can't be reached: {1}")]
    Unreachable(String, String),
}

/// Something that fetches from the web.
pub trait Net: fmt::Debug + Send + Sync {
    /// What is at an address, when it has at most so many bytes.
    ///
    /// # Errors
    ///
    /// Says why there is nothing.
    fn get(&self, address: &str, most: u64) -> Result<Vec<u8>, CantFetch>;
}

/// What may be reached.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reach {
    /// Only what everybody can reach, and only over HTTPS. For addresses that
    /// come from a file or a site.
    Public,
    /// This computer and those around it, too. For addresses that somebody
    /// gives.
    Near,
}

/// The web itself. A site that is busy is asked again after a while, so what
/// it fetches may take a minute.
#[derive(Clone, Debug)]
pub struct Web {
    agent: Agent,
    reach: Reach,
    turns: Arc<Mutex<Turns>>,
}

impl Web {
    /// Fetches from as far as `reach` goes.
    #[must_use]
    pub fn new(reach: Reach) -> Self {
        let config = Agent::config_builder()
            .https_only(reach == Reach::Public)
            .max_redirects(6)
            .max_idle_connections_per_host(8)
            .http_status_as_error(false)
            .timeout_connect(Some(Duration::from_secs(10)))
            .timeout_global(Some(Duration::from_secs(90)))
            .build();
        let lookup = Lookup {
            own: DefaultResolver::default(),
            reach,
        };
        Self {
            agent: Agent::with_parts(config, DefaultConnector::default(), lookup),
            reach,
            turns: Arc::default(),
        }
    }
}

impl Net for Web {
    fn get(&self, address: &str, most: u64) -> Result<Vec<u8>, CantFetch> {
        let address = address.trim();
        if address.starts_with("data:") {
            let own = data_in(address).filter(|own| own.len() as u64 <= most);
            return own.ok_or_else(|| CantFetch::NotAnAddress(short(address)));
        }
        let lower = address.to_ascii_lowercase();
        let is_known = lower.starts_with("https://")
            || (self.reach == Reach::Near && lower.starts_with("http://"));
        if !is_known {
            return Err(CantFetch::NotAnAddress(short(address)));
        }
        let host = host(address);
        let why = |error: ureq::Error| match error {
            ureq::Error::BodyExceedsLimit(_) => CantFetch::TooLarge(host.clone(), most >> 20),
            ureq::Error::BadUri(_) | ureq::Error::Http(_) => {
                CantFetch::NotAnAddress(short(address))
            }
            other => CantFetch::Unreachable(host.clone(), other.to_string()),
        };
        let mut turn = 0;
        loop {
            self.wait_for_turn(address);
            let mut answer = match self.agent.get(address).call() {
                Ok(answer) => answer,
                Err(error) if turn == 0 && is_passing(&error) => {
                    thread::sleep(Duration::from_secs(1));
                    turn += 1;
                    continue;
                }
                Err(error) => return Err(why(error)),
            };
            let status = answer.status();
            if status.is_success() {
                let body = answer.body_mut().with_config().limit(most);
                return body.read_to_vec().map_err(why);
            }
            let after = answer.headers().get("retry-after");
            let after = after.and_then(|own| own.to_str().ok()?.trim().parse().ok());
            match pause(turn, status.as_u16(), after) {
                Some(pause) => thread::sleep(pause),
                None => return Err(CantFetch::Refused(host, status.as_u16())),
            }
            turn += 1;
        }
    }
}

impl Web {
    /// Waits until a site that only wants to be asked so often may be asked.
    fn wait_for_turn(&self, address: &str) {
        let shy = SHY.iter().find(|(start, _)| address.starts_with(start));
        let Some((site, most)) = shy else { return };
        loop {
            let mut turns = self.turns.lock().unwrap_or_else(PoisonError::into_inner);
            let wait = turns.take(site, *most, Instant::now());
            drop(turns);
            match wait {
                Some(wait) => thread::sleep(wait),
                None => return,
            }
        }
    }
}

/// Sites that say how many times in a minute somebody they don't know may ask.
const SHY: [(&str, usize); 1] = [("https://commons.wikimedia.org/w/", 10)];

/// When sites were asked.
#[derive(Debug, Default)]
struct Turns(HashMap<&'static str, VecDeque<Instant>>);

impl Turns {
    /// Takes a turn, or says how long it is until there is one.
    fn take(&mut self, site: &'static str, most: usize, now: Instant) -> Option<Duration> {
        const MINUTE: Duration = Duration::from_secs(61);
        let turns = self.0.entry(site).or_default();
        while turns.front().is_some_and(|first| now - *first >= MINUTE) {
            turns.pop_front();
        }
        if turns.len() < most {
            turns.push_back(now);
            return None;
        }
        turns
            .front()
            .map(|first| MINUTE.saturating_sub(now - *first))
    }
}

/// How long to wait until a site that is busy is asked again, when that makes
/// sense at all. `after` is how many seconds it asks for itself.
fn pause(turn: usize, status: u16, after: Option<u64>) -> Option<Duration> {
    let usual = match status {
        429 => 5,
        500 | 502..=504 => 1,
        _ => return None,
    };
    let seconds = after.unwrap_or(0).max(usual);
    (turn < 2 && seconds <= 61).then(|| Duration::from_secs(seconds))
}

/// Whether something that went wrong may go well a moment later.
fn is_passing(error: &ureq::Error) -> bool {
    match error {
        ureq::Error::Io(error) => error.kind() != io::ErrorKind::ConnectionRefused,
        ureq::Error::ConnectionFailed => true,
        _ => false,
    }
}

/// The part of an address that says who is asked.
fn host(address: &str) -> String {
    let uri = address.parse::<Uri>().ok();
    let host = uri.as_ref().and_then(Uri::host);
    host.map_or_else(|| short(address), ToOwned::to_owned)
}

/// An address that isn't longer than anybody wants to read.
fn short(address: &str) -> String {
    let mut start: String = address.chars().take(80).collect();
    if start.len() < address.len() {
        start.push('…');
    }
    start
}

/// What an address that starts with `data:` holds itself. None for others.
#[must_use]
pub fn data_in(address: &str) -> Option<Vec<u8>> {
    let (kind, content) = address.trim().strip_prefix("data:")?.split_once(',')?;
    let plain = percent(content);
    if !kind.trim_end().ends_with(";base64") {
        return Some(plain);
    }
    let letters: Vec<u8> = plain
        .into_iter()
        .filter(|letter| !letter.is_ascii_whitespace())
        .collect();
    BASE64.decode(letters).ok()
}

/// Words with `%20` and the like in them as what they stand for.
fn percent(text: &str) -> Vec<u8> {
    let mut plain = Vec::with_capacity(text.len());
    let mut rest = text.as_bytes();
    while let [first, others @ ..] = rest {
        let code = others.get(..2).filter(|_| *first == b'%');
        let code = code.and_then(|code| std::str::from_utf8(code).ok());
        let code = code.and_then(|code| u8::from_str_radix(code, 16).ok());
        plain.push(code.unwrap_or(*first));
        rest = if code.is_some() { &others[2..] } else { others };
    }
    plain
}

/// Looks up where a name leads, and refuses what mustn't be reached. Because
/// it is asked for every step on the way, no detour gets around it.
#[derive(Debug)]
struct Lookup {
    own: DefaultResolver,
    reach: Reach,
}

impl Resolver for Lookup {
    fn resolve(
        &self,
        uri: &Uri,
        config: &Config,
        timeout: NextTimeout,
    ) -> Result<ResolvedSocketAddrs, ureq::Error> {
        let found = self.own.resolve(uri, config, timeout)?;
        if self.reach == Reach::Near {
            return Ok(found);
        }
        let mut open = self.empty();
        for address in found.iter().filter(|address| is_public(address.ip())) {
            open.push(*address);
        }
        if open.is_empty() {
            return Err(ureq::Error::HostNotFound);
        }
        Ok(open)
    }
}

/// Whether an address is one on the internet, and not in somebody's house.
fn is_public(address: IpAddr) -> bool {
    match address {
        IpAddr::V4(own) => {
            let [first, second, ..] = own.octets();
            let is_shared = first == 100 && (64..128).contains(&second);
            let is_tested = first == 198 && (18..20).contains(&second);
            !(own.is_private()
                || own.is_loopback()
                || own.is_link_local()
                || own.is_multicast()
                || own.is_broadcast()
                || own.is_documentation()
                || first == 0
                || first >= 240
                || is_shared
                || is_tested)
        }
        IpAddr::V6(own) => {
            if let Some(inner) = own.to_ipv4_mapped() {
                return is_public(IpAddr::V4(inner));
            }
            // Everything on the internet starts with 2 or 3.
            own.segments()[0] & 0xE000 == 0x2000
        }
    }
}

#[cfg(test)]
#[path = "net_tests.rs"]
mod tests;
