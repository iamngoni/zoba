//
//  Zoba
//  testing.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What tests of updates share: a place on this computer where they publish
//! releases, and a Zoba that can be replaced without harm.
//!
//! The place answers the way GitHub does: the newest release leads to one with
//! a number, and that to a store with another name. And it can be told to go
//! wrong.
#![allow(
    clippy::unwrap_used,
    clippy::missing_panics_doc,
    reason = "a helper that breaks should fail its test"
)]

#[cfg(test)]
mod programs;

use std::{
    collections::{HashMap, VecDeque},
    fmt::Write as _,
    fs,
    io::{BufRead as _, BufReader, Write as _},
    net::{Shutdown, TcpListener, TcpStream},
    path::{Path, PathBuf},
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    thread,
    time::Duration,
};

use aws_lc_rs::signature::{Ed25519KeyPair, KeyPair as _};
use base64::{Engine as _, engine::general_purpose::STANDARD as BASE64};

#[cfg(test)]
pub(crate) use self::programs::{Setup, program};
use crate::{
    CantUpdate, Stuck, Updates, Version,
    keys::Keys,
    list::Sum,
    net::Releases,
    place::{New, Place},
};

/// How long a test waits for somebody who is silent. Computers that are busy
/// need a while for everything.
pub(crate) const SILENCE: Duration = Duration::from_secs(4);

/// How an answer of the store can go wrong.
#[derive(Clone, Copy, Debug)]
pub enum Mishap {
    /// It hangs up after so many bytes.
    Cut(usize),
    /// It says nothing more after so many bytes.
    Stall(usize),
    /// It says no.
    Refuse(u16),
    /// It sends everything, whatever it was asked for.
    Whole,
    /// It sends another part than the one it was asked for.
    Other,
    /// It doesn't say how much there is.
    Untold,
    /// It sends something else.
    Instead(&'static str),
    /// All is well, this time.
    Nothing,
}

#[derive(Debug, Default)]
struct Held {
    newest: String,
    /// By their whole path.
    files: HashMap<String, Vec<u8>>,
    mishaps: VecDeque<Mishap>,
    asked: Vec<String>,
}

/// The place itself.
#[derive(Clone, Debug)]
pub struct Site {
    pub(crate) at: String,
    held: Arc<Mutex<Held>>,
}

/// Something that signs, always the same way for the same number.
pub(crate) fn signer(number: u8) -> Ed25519KeyPair {
    Ed25519KeyPair::from_seed_unchecked(&[number; 32]).unwrap()
}

/// The public half, as `openssl` writes it.
pub(crate) fn pem(signer: &Ed25519KeyPair) -> String {
    let mut key = vec![
        0x30, 0x2a, 0x30, 0x05, 0x06, 0x03, 0x2b, 0x65, 0x70, 0x03, 0x21, 0x00,
    ];
    key.extend(signer.public_key().as_ref());
    format!(
        "-----BEGIN PUBLIC KEY-----\n{}\n-----END PUBLIC KEY-----\n",
        BASE64.encode(key)
    )
}

/// The keys that go with what a [`Site`] publishes.
pub(crate) fn keys() -> Keys {
    Keys::read(&pem(&signer(7)))
}

impl Default for Site {
    fn default() -> Self {
        Self::new()
    }
}

impl Site {
    /// Opens it, with nothing there yet.
    #[must_use]
    pub fn new() -> Self {
        let door = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = door.local_addr().unwrap().port();
        let held = Arc::new(Mutex::new(Held::default()));
        let own = Arc::clone(&held);
        thread::spawn(move || {
            for guest in door.incoming() {
                let own = Arc::clone(&own);
                thread::spawn(move || answer(&guest.unwrap(), &own, port));
            }
        });
        Self {
            at: format!("http://127.0.0.1:{port}/releases"),
            held,
        }
    }

    fn held(&self) -> MutexGuard<'_, Held> {
        self.held.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Puts a release there, as the newest, with a list that is signed.
    pub fn publish(&self, version: &str, files: &[(&str, &[u8])]) {
        let mut list = String::new();
        for (kind, bytes) in files {
            writeln!(list, "{}  Zoba-{version}-{kind}", Sum::of(bytes)).unwrap();
            self.put(version, &format!("Zoba-{version}-{kind}"), bytes);
        }
        self.put(version, "SHA256SUMS", list.as_bytes());
        let signature = BASE64.encode(signer(7).sign(list.as_bytes())) + "\n";
        self.put(version, "SHA256SUMS.sig", signature.as_bytes());
        version.clone_into(&mut self.held().newest);
    }

    /// Puts one file there, or another in its place.
    pub fn put(&self, version: &str, name: &str, bytes: &[u8]) {
        let path = format!("/v{version}/{name}");
        self.held().files.insert(path, bytes.to_vec());
    }

    /// Takes one away.
    pub fn take_away(&self, version: &str, name: &str) {
        self.held().files.remove(&format!("/v{version}/{name}"));
    }

    /// Has the next answers of the store go wrong, one after the other.
    pub fn go_wrong(&self, mishaps: &[Mishap]) {
        self.held().mishaps.extend(mishaps);
    }

    /// What the store was asked for since the last time, with the part.
    #[must_use]
    pub fn asked(&self) -> Vec<String> {
        std::mem::take(&mut self.held().asked)
    }

    /// The way there, for somebody who doesn't wait long.
    pub(crate) fn releases(&self) -> Releases {
        Releases::with(&self.at, SILENCE, |_| Duration::from_millis(1))
    }
}

/// Answers one question, and hangs up.
fn answer(guest: &TcpStream, held: &Mutex<Held>, port: u16) {
    let mut lines = BufReader::new(guest).lines().map(Result::unwrap);
    let Some(first) = lines.next() else { return };
    let path = first.split(' ').nth(1).unwrap().to_owned();
    let part = lines
        .by_ref()
        .take_while(|line| !line.is_empty())
        .find_map(|line| Some(line.to_lowercase().strip_prefix("range: ")?.to_owned()));
    let mut held = held.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(name) = path.strip_prefix("/releases/latest/download/") {
        let to = format!("/releases/download/v{}/{name}", held.newest);
        return say(guest, 302, &format!("Location: {to}\r\n"), b"");
    }
    if let Some(file) = path.strip_prefix("/releases/download") {
        let to = format!("http://localhost:{port}/store{file}?for=a-while");
        return say(guest, 302, &format!("Location: {to}\r\n"), b"");
    }
    let name = path.strip_prefix("/store").unwrap();
    let name = name.strip_suffix("?for=a-while").unwrap().to_owned();
    let from = part.as_deref().map(|part| {
        let from = part.strip_prefix("bytes=").unwrap();
        from.strip_suffix('-').unwrap().parse::<usize>().unwrap()
    });
    held.asked.push(match from {
        Some(from) => format!("{name} from {from}"),
        None => name.clone(),
    });
    let file = held.files.get(&name).cloned();
    let mishap = file.as_ref().and_then(|_| held.mishaps.pop_front());
    drop(held);
    match file {
        Some(file) => send(guest, &file, from, mishap),
        None => say(guest, 404, "", b"Not Found"),
    }
}

/// Sends a file, or the part that is asked for.
fn send(guest: &TcpStream, file: &[u8], from: Option<usize>, mishap: Option<Mishap>) {
    match mishap {
        Some(Mishap::Refuse(status)) => return say(guest, status, "", b"Go away"),
        Some(Mishap::Instead(text)) => return say(guest, 200, "", text.as_bytes()),
        _ => {}
    }
    let from = from.filter(|_| !matches!(mishap, Some(Mishap::Whole)));
    let all = file.len();
    if from.is_some_and(|from| from >= all) {
        return say(
            guest,
            416,
            &format!("Content-Range: bytes */{all}\r\n"),
            b"",
        );
    }
    let bytes = &file[from.unwrap_or(0)..];
    let head = match from {
        Some(mut from) => {
            from += usize::from(matches!(mishap, Some(Mishap::Other)));
            format!("Content-Range: bytes {from}-{}/{all}\r\n", all - 1)
        }
        None => String::new(),
    };
    let status = if from.is_some() { 206 } else { 200 };
    match mishap {
        Some(Mishap::Cut(count)) => begin(guest, status, &head, bytes.len(), &bytes[..count]),
        Some(Mishap::Stall(count)) => {
            begin(guest, status, &head, bytes.len(), &bytes[..count]);
            thread::sleep(SILENCE + SILENCE / 2);
        }
        Some(Mishap::Untold) => {
            let mut to = guest;
            write!(to, "HTTP/1.1 {status} So\r\nConnection: close\r\n\r\n").unwrap();
            to.write_all(bytes).unwrap();
        }
        _ => say(guest, status, &head, bytes),
    }
    let _ = guest.shutdown(Shutdown::Both);
}

fn say(guest: &TcpStream, status: u16, head: &str, bytes: &[u8]) {
    begin(guest, status, head, bytes.len(), bytes);
}

/// Says how much there is, and sends some of it. Whoever asked may have gone.
fn begin(mut guest: &TcpStream, status: u16, head: &str, all: usize, bytes: &[u8]) {
    let head =
        format!("HTTP/1.1 {status} So\r\nContent-Length: {all}\r\nConnection: close\r\n{head}\r\n");
    let _ = guest.write_all(head.as_bytes());
    let _ = guest.write_all(bytes);
    let _ = guest.flush();
}

/// A place where Zoba is a file with some words in it. Words that begin with
/// "wrong: " are a version that doesn't work, and with "stuck: " one that
/// can't be put there.
#[derive(Debug)]
pub(crate) struct Stand(pub(crate) PathBuf);

impl Place for Stand {
    fn kind(&self) -> String {
        "a.txt".to_owned()
    }

    fn unpack(&self, new: &New<'_>) -> Result<(), CantUpdate> {
        let words = fs::read_to_string(new.file)?;
        fs::write(new.room.join("Zoba"), &words)?;
        words
            .strip_prefix("wrong: ")
            .map_or(Ok(()), |why| Err(CantUpdate::Unfit(why.to_owned())))
    }

    fn put(&self, new: &New<'_>) -> Result<(), CantUpdate> {
        let words = fs::read_to_string(new.room.join("Zoba"))?;
        if let Some(why) = words.strip_prefix("stuck: ") {
            return Err(CantUpdate::Broken(std::io::Error::other(why.to_owned())));
        }
        Ok(fs::rename(new.room.join("Zoba"), &self.0)?)
    }

    fn app(&self) -> PathBuf {
        self.0.clone()
    }

    fn tidy(&self) {
        let _ = fs::remove_file(self.0.with_extension("old"));
    }
}

/// A computer where Zoba is a file with some words in it, and a place that
/// publishes newer ones. What asks for them is as old as this Zoba.
#[derive(Debug)]
pub struct Stage {
    folder: PathBuf,
    /// Where they are published.
    pub site: Site,
}

impl Stage {
    /// Puts the old one in a folder.
    #[must_use]
    pub fn new(folder: &Path) -> Self {
        fs::create_dir_all(folder).unwrap();
        fs::write(folder.join("Zoba"), "the old one").unwrap();
        Self {
            folder: folder.to_owned(),
            site: Site::new(),
        }
    }

    /// What finds newer versions for the one that is there.
    #[must_use]
    pub fn updates(&self) -> Updates {
        Updates::with(
            Version::OWN,
            self.site.releases(),
            keys(),
            &self.folder.join("data"),
            Ok(Arc::new(Stand(self.app()))),
        )
    }

    /// The same for one that can't be replaced where it is.
    #[must_use]
    pub fn stuck(&self, why: Stuck) -> Updates {
        Updates::with(
            Version::OWN,
            self.site.releases(),
            keys(),
            &self.folder.join("data"),
            Err(why),
        )
    }

    /// Publishes a version that says something. When that begins with "wrong: ",
    /// it doesn't work here, and with "stuck: " it can't be put in place.
    pub fn publish(&self, version: &str, words: &str) {
        self.site.publish(version, &[("a.txt", words.as_bytes())]);
    }

    /// The same, with what `news.json` says about it.
    pub fn publish_with_news(&self, version: &str, words: &str, news: &str) {
        let files = [("a.txt", words.as_bytes()), ("news.json", news.as_bytes())];
        self.site.publish(version, &files);
    }

    /// Where the Zoba is that is installed.
    #[must_use]
    pub fn app(&self) -> PathBuf {
        self.folder.join("Zoba")
    }

    /// What it says.
    #[must_use]
    pub fn installed(&self) -> String {
        fs::read_to_string(self.app()).unwrap()
    }
}
