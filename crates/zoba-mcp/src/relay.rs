//
//  Zoba
//  relay.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! An agent's side of the connection.
//!
//! Every agent that has Zoba set up has one of these, also when it never
//! designs anything. So it only looks for Zoba when there is something to do,
//! and starts it when it isn't running. When Zoba is closed or updated in the
//! meantime, it finds the next one.

use std::{
    collections::HashMap,
    fmt, fs,
    io::{self, BufReader, ErrorKind},
    net::Shutdown,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        mpsc::{Sender, channel},
    },
    thread,
    time::{Duration, Instant},
};

use thiserror::Error;
use zoba_engine::Places;
use zoba_file::JsonMap;

use crate::{
    desk::lock,
    socket::{Stream, way_in},
    wire::{
        Answer, Call, Hello, RELEASE, Said, VERSION, Welcome, Word, hear, is_away, is_older, say,
    },
};

/// How long Zoba may take to open.
const TO_OPEN: Duration = Duration::from_secs(30);

/// How long to wait before starting it once more. One that was just closing
/// may have been in the way.
const START_AGAIN: Duration = Duration::from_secs(5);

/// How long it may take to say who it is.
const TO_WELCOME: Duration = Duration::from_secs(10);

/// How often to look whether it is there.
const LOOK_EVERY: Duration = Duration::from_millis(20);

/// How often a call is made when Zoba stops before it was answered.
const TRIES: usize = 2;

/// Why Zoba didn't do what it was asked.
#[derive(Debug, Error)]
pub enum Unheard {
    /// It isn't running, and can't be started.
    #[error("Zoba couldn't be started: {0}")]
    CantStart(io::Error),
    /// It was started, but nothing came of it.
    #[error("Zoba was started, but it didn't open. Ask the user to open it, and try again")]
    NeverCame,
    /// The one that is open is from before an update, and talks in another way.
    #[error(
        "the Zoba that is open is version {0}, which can't work with version {RELEASE}. Ask the \
         user to quit it and open it again"
    )]
    TooOld(String),
    /// This side is from before an update.
    #[error(
        "Zoba was updated to version {0}, and your side of it is still version {RELEASE}. Ask the \
         user to have you connect to the MCP server `zoba` again, or to start you again"
    )]
    TooNew(String),
    /// It stopped in the middle of the work.
    #[error(
        "Zoba stopped while it worked on this, so it may be done or not. Everything from before is \
         safe. Look with `history` or `read` before you do it again"
    )]
    Stopped,
    /// Something is in the way.
    #[error("Zoba can't be reached: {0}")]
    Broken(#[from] io::Error),
}

/// Starts Zoba, without waiting until it is ready.
type Start = Box<dyn Fn() -> io::Result<()> + Send + Sync>;

/// An agent's side. It finds Zoba, and starts it when that is needed.
pub struct Relay {
    /// Where Zoba keeps its things.
    data: PathBuf,
    /// The folder the agent works in.
    folder: Option<PathBuf>,
    start: Start,
    /// How long Zoba may take to open.
    patience: Duration,
    line: Mutex<Option<Arc<Line>>>,
}

impl fmt::Debug for Relay {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Relay")
            .field("folder", &self.folder)
            .finish_non_exhaustive()
    }
}

/// The folder an agent works in: the one it says, or the one it was started
/// in. `None` for one that works in no project, such as a chat.
#[must_use]
pub fn project(said: Option<PathBuf>, here: Option<PathBuf>, home: &Path) -> Option<PathBuf> {
    let folder = said.filter(|said| said.is_dir()).or(here)?;
    (folder.parent().is_some() && folder != home).then_some(folder)
}

impl Relay {
    /// An agent's side, for one that works in this folder. `start` starts
    /// Zoba without waiting for it.
    #[must_use]
    pub fn new(
        places: &Places,
        folder: Option<PathBuf>,
        start: impl Fn() -> io::Result<()> + Send + Sync + 'static,
    ) -> Self {
        Self {
            data: places.data.clone(),
            folder,
            start: Box::new(start),
            patience: TO_OPEN,
            line: Mutex::default(),
        }
    }

    /// Has Zoba use a tool for an agent that people know by this name. A tool
    /// that only reads is used again when Zoba stopped before it answered.
    ///
    /// # Errors
    ///
    /// Says why Zoba can't be asked, or that it stopped. What a tool can't do
    /// is an answer.
    pub fn call(
        &self,
        name: &str,
        tool: &str,
        args: &JsonMap,
        only_reads: bool,
    ) -> Result<Answer, Unheard> {
        for _ in 0..TRIES {
            match self.line(name)?.ask(tool, args) {
                Ok(answer) => return Ok(answer),
                Err(Cut::Before) => {}
                Err(Cut::Meanwhile) if only_reads => {}
                Err(Cut::Meanwhile) => break,
            }
        }
        Err(Unheard::Stopped)
    }

    /// The connection, which is made when there is none.
    fn line(&self, name: &str) -> Result<Arc<Line>, Unheard> {
        let mut own = lock(&self.line);
        if let Some(line) = own.as_ref().filter(|line| line.is_open()) {
            return Ok(Arc::clone(line));
        }
        let line = self.connect(name)?;
        *own = Some(Arc::clone(&line));
        Ok(line)
    }

    fn connect(&self, name: &str) -> Result<Arc<Line>, Unheard> {
        // Zoba may never have been here.
        fs::create_dir_all(&self.data)?;
        let path = way_in(&self.data)?;
        let hello = Hello {
            zoba: VERSION,
            release: RELEASE.to_owned(),
            name: name.to_owned(),
            folder: self.folder.clone(),
            ..Hello::default()
        };
        let since = Instant::now();
        let mut started: Option<Instant> = None;
        loop {
            match Line::open(&path, &hello) {
                Err(Unheard::Broken(error)) if is_away(&error) => {}
                done => return done,
            }
            if since.elapsed() > self.patience {
                return Err(Unheard::NeverCame);
            }
            if started.is_none_or(|at| at.elapsed() > START_AGAIN) {
                (self.start)().map_err(Unheard::CantStart)?;
                started = Some(Instant::now());
            }
            thread::sleep(LOOK_EVERY);
        }
    }
}

impl Drop for Relay {
    fn drop(&mut self) {
        if let Some(line) = lock(&self.line).take() {
            line.hang_up();
        }
    }
}

/// How a call was cut off.
enum Cut {
    /// Before Zoba began, so nothing was done.
    Before,
    /// Nobody knows how far it came.
    Meanwhile,
}

/// A connection to one Zoba.
struct Line {
    to: Mutex<Stream>,
    /// The calls that haven't been answered. `None` once it was cut.
    waiting: Mutex<Option<Waiting>>,
}

#[derive(Default)]
struct Waiting {
    /// How many calls there have been.
    made: u64,
    calls: HashMap<u64, Sender<Word>>,
    /// What to tell with the next answer.
    note: Option<String>,
}

impl Line {
    fn open(path: &Path, hello: &Hello) -> Result<Arc<Self>, Unheard> {
        let mut to = Stream::connect(path)?;
        to.set_read_timeout(Some(TO_WELCOME))?;
        let mut from = BufReader::new(to.try_clone()?);
        say(&mut to, hello)?;
        let welcome: Option<Welcome> = hear(&mut from)?;
        let welcome = welcome
            .ok_or(ErrorKind::UnexpectedEof)
            .map_err(io::Error::from)?;
        let is_older = is_older(&welcome.release);
        if welcome.zoba != VERSION {
            return Err(if is_older {
                Unheard::TooOld(welcome.release)
            } else {
                Unheard::TooNew(welcome.release)
            });
        }
        to.set_read_timeout(None)?;
        // A newer one that talks the same way is no matter: Zoba updates itself
        // while agents are at work.
        let note = is_older.then(|| {
            format!(
                "Take note: Zoba was updated to version {RELEASE}, but the one that is open is \
                 still {}. Ask the user to quit it and open it again.",
                welcome.release
            )
        });
        let line = Arc::new(Self {
            to: Mutex::new(to),
            waiting: Mutex::new(Some(Waiting {
                note,
                ..Waiting::default()
            })),
        });
        let own = Arc::clone(&line);
        thread::Builder::new()
            .name("answers".to_owned())
            .spawn(move || own.listen(from))?;
        Ok(line)
    }

    /// Hands out what Zoba says until the connection is cut.
    fn listen(&self, mut from: BufReader<Stream>) {
        while let Ok(Some(mut word)) = hear::<Word>(&mut from) {
            let mut waiting = lock(&self.waiting);
            let Some(waiting) = waiting.as_mut() else {
                break;
            };
            let call = if let Word::Done(id, answer) = &mut word {
                let call = waiting.calls.remove(id);
                if call.is_some() {
                    answer.parts.extend(waiting.note.take().map(Said::Text));
                }
                call
            } else {
                waiting.calls.get(&word.id()).cloned()
            };
            // Whoever asked may have given up.
            let _ = call.map(|call| call.send(word));
        }
        self.hang_up();
    }

    fn is_open(&self) -> bool {
        lock(&self.waiting).is_some()
    }

    /// Whoever still waits hears that there will be no answer.
    fn hang_up(&self) {
        *lock(&self.waiting) = None;
        let _ = lock(&self.to).shutdown(Shutdown::Both);
    }

    fn ask(&self, tool: &str, args: &JsonMap) -> Result<Answer, Cut> {
        let (tell, told) = channel();
        let id = {
            let mut waiting = lock(&self.waiting);
            let waiting = waiting.as_mut().ok_or(Cut::Before)?;
            waiting.made += 1;
            waiting.calls.insert(waiting.made, tell);
            waiting.made
        };
        let call = Call {
            id,
            tool: tool.to_owned(),
            args: args.clone(),
        };
        if say(&mut *lock(&self.to), &call).is_err() {
            // Only half of it can have arrived, and Zoba leaves that alone.
            self.hang_up();
            return Err(Cut::Before);
        }
        // What was said before a connection is cut still arrives, so what
        // wasn't heard of was never begun.
        let mut cut = Cut::Before;
        loop {
            match told.recv() {
                Ok(Word::Done(_, answer)) => return Ok(answer),
                Ok(Word::Begun(_)) => cut = Cut::Meanwhile,
                Ok(Word::Closing(_)) => {
                    self.hang_up();
                    return Err(cut);
                }
                Err(_) => return Err(cut),
            }
        }
    }
}

#[cfg(test)]
#[path = "relay_tests.rs"]
mod tests;
