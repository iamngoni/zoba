//
//  Zoba
//  testing.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! A site on this Mac with only what tests put there, and one browser for all
//! of them.

use std::{
    collections::HashMap,
    io::{BufRead, BufReader, Write},
    net::{SocketAddr, TcpListener, TcpStream},
    ops::Deref,
    sync::{
        Arc, Mutex, MutexGuard, PoisonError, Weak,
        atomic::{AtomicBool, Ordering},
    },
    thread,
};

use crate::Browser;

/// Programs that show pages call this first of all. Tests have no `main` of
/// their own, and without it every one of them puts an icon in the Dock.
#[cfg(target_os = "macos")]
#[used]
#[unsafe(link_section = "__DATA,__mod_init_func")]
static FIRST: extern "C" fn() = {
    extern "C" fn first() {
        crate::stand_in();
    }
    first
};

/// A browser that several tests use at once. It ends after the last of them.
#[derive(Debug)]
pub struct Lent {
    browser: Browser,
    _profile: tempfile::TempDir,
}

impl Deref for Lent {
    type Target = Browser;

    fn deref(&self) -> &Browser {
        &self.browser
    }
}

/// The browser that tests share. It is the one of whoever runs them, with a
/// profile that goes away.
///
/// # Panics
///
/// When there is no room for the profile.
#[must_use]
#[expect(clippy::expect_used, reason = "tests can't go on without")]
pub fn browser() -> Arc<Lent> {
    static SHARED: Mutex<Weak<Lent>> = Mutex::new(Weak::new());
    let mut shared = SHARED.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(own) = shared.upgrade() {
        return own;
    }
    let profile = tempfile::Builder::new().prefix("zoba-web-").tempdir();
    let profile = profile.expect("a folder for the profile");
    let own = Arc::new(Lent {
        browser: Browser::new(profile.path().to_owned()),
        _profile: profile,
    });
    *shared = Arc::downgrade(&own);
    own
}

/// What a site answers with.
#[derive(Clone, Debug)]
struct Sent {
    status: u16,
    mime: String,
    body: Vec<u8>,
}

/// A site that only this Mac can reach.
#[derive(Debug)]
pub struct Site {
    at: SocketAddr,
    own: Arc<Shared>,
}

#[derive(Debug, Default)]
struct Shared {
    pages: Mutex<HashMap<String, Sent>>,
    asked: Mutex<Vec<String>>,
    is_over: AtomicBool,
}

fn lock<T>(own: &Mutex<T>) -> MutexGuard<'_, T> {
    own.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Site {
    /// A site with these pages of HTML, each with its path.
    ///
    /// # Panics
    ///
    /// When this Mac has no port for it.
    #[must_use]
    #[expect(clippy::expect_used, reason = "tests can't go on without")]
    pub fn new(pages: &[(&str, &str)]) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a port for a site");
        let at = listener.local_addr().expect("the address of a site");
        let site = Self {
            at,
            own: Arc::default(),
        };
        for (path, html) in pages {
            site.put(path, "text/html; charset=utf-8", html.as_bytes());
        }
        let own = Arc::clone(&site.own);
        thread::spawn(move || {
            for stream in listener.incoming().map_while(Result::ok) {
                if own.is_over.load(Ordering::Relaxed) {
                    break;
                }
                let own = Arc::clone(&own);
                thread::spawn(move || drop(own.answer(&stream)));
            }
        });
        site
    }

    /// Puts something on it, or something else in its place.
    pub fn put(&self, path: &str, mime: &str, body: &[u8]) {
        self.send(path, 200, mime, body);
    }

    /// The same with a status, such as 404.
    pub fn send(&self, path: &str, status: u16, mime: &str, body: &[u8]) {
        let sent = Sent {
            status,
            mime: mime.to_owned(),
            body: body.to_vec(),
        };
        lock(&self.own.pages).insert(path.to_owned(), sent);
    }

    /// The address of one of its pages.
    #[must_use]
    pub fn at(&self, path: &str) -> String {
        format!("http://{}{path}", self.at)
    }

    /// What it was asked for so far: the first line of each, and who asked.
    #[must_use]
    pub fn asked(&self) -> Vec<String> {
        lock(&self.own.asked).clone()
    }
}

impl Shared {
    fn answer(&self, stream: &TcpStream) -> std::io::Result<()> {
        let mut lines = BufReader::new(stream).lines();
        let first = lines.next().transpose()?.unwrap_or_default();
        let mut agent = String::new();
        for line in lines {
            let line = line?;
            if line.is_empty() {
                break;
            }
            if let Some(own) = line.to_lowercase().strip_prefix("user-agent: ") {
                own.clone_into(&mut agent);
            }
        }
        let path = first.split(' ').nth(1).unwrap_or("/");
        let path = path.split('?').next().unwrap_or("/");
        lock(&self.asked).push(format!("{first} {agent}"));
        let sent = lock(&self.pages).get(path).cloned();
        let sent = sent.unwrap_or_else(|| Sent {
            status: 404,
            mime: "text/plain".to_owned(),
            body: b"not here".to_vec(),
        });
        let mut stream = stream;
        write!(
            stream,
            "HTTP/1.1 {} Yes\r\nContent-Type: {}\r\nContent-Length: {}\r\nCache-Control: \
             no-store\r\nConnection: close\r\n\r\n",
            sent.status,
            sent.mime,
            sent.body.len()
        )?;
        stream.write_all(&sent.body)?;
        stream.flush()
    }
}

impl Drop for Site {
    fn drop(&mut self) {
        self.own.is_over.store(true, Ordering::Relaxed);
        // It only looks up when somebody comes.
        drop(TcpStream::connect(self.at));
    }
}
