//
//  Zoba
//  engine.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Everything that is open, and everyone who works in it.
//!
//! There is one engine for each person using a Mac, in the running Zoba.
//! Agents in different designs never wait for each other.

mod files;

use std::{
    fmt,
    fs::{self, File, TryLockError},
    io,
    path::{Path, PathBuf},
    sync::{Arc, Condvar, Mutex, PoisonError, Weak},
    thread,
    time::Duration,
};

use zoba_doc::{Document, LibraryDocs};
use zoba_file::IdMaker;

use crate::{
    Author, Clock, Design, EngineError, Event, Known, Made, Notice, Places, Trouble,
    design::{has_conflict, lock, title_of},
    disk::{Disk, real},
    rooms,
    shelf::{digest, text},
    state::State,
    tidy::tidy,
};

/// How often to look for a library that couldn't be opened, in milliseconds.
const LOOK_FOR_LIBRARIES: i64 = 10_000;

/// Looks after open designs. Every clone is the same engine.
#[derive(Clone)]
pub struct Engine(Arc<Shared>);

impl fmt::Debug for Engine {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Engine({})", self.0.places.data.display())
    }
}

type Listener = Arc<dyn Fn(&Event) + Send + Sync>;

pub(crate) struct Shared {
    places: Places,
    clock: Clock,
    /// Locked for as long as Zoba runs.
    _running: File,
    designs: Mutex<Vec<Design>>,
    /// Designs are opened one at a time, so none is ever opened twice.
    opening: Mutex<()>,
    /// Zoba itself has one design at a time, to do something with its file.
    filing: Mutex<()>,
    /// Libraries are linked one at a time, so the latest version stays.
    linking: Mutex<()>,
    agents: Mutex<Vec<Member>>,
    listeners: Mutex<Vec<(u64, Listener)>>,
    front: Mutex<Option<Design>>,
    looked_for_libraries: Mutex<i64>,
    bell: Arc<Bell>,
}

/// Wakes the thread that saves and looks at files.
#[derive(Default)]
struct Bell {
    rung: Mutex<bool>,
    heard: Condvar,
}

impl Bell {
    fn ring(&self) {
        *lock(&self.rung) = true;
        self.heard.notify_all();
    }

    fn wait(&self, longest: Option<Duration>) {
        let mut rung = lock(&self.rung);
        if !*rung {
            rung = match longest {
                Some(longest) => {
                    let waited = self.heard.wait_timeout(rung, longest);
                    waited.unwrap_or_else(PoisonError::into_inner).0
                }
                None => self
                    .heard
                    .wait(rung)
                    .unwrap_or_else(PoisonError::into_inner),
            };
        }
        *rung = false;
    }
}

impl Drop for Shared {
    fn drop(&mut self) {
        self.bell.ring();
    }
}

/// An agent's connection. The agent is gone when this is.
#[derive(Debug)]
pub struct Session {
    author: Author,
    engine: Weak<Shared>,
}

impl Session {
    /// Who the agent's changes are by.
    #[must_use]
    pub const fn author(&self) -> &Author {
        &self.author
    }
}

impl fmt::Debug for Shared {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Shared")
    }
}

/// An agent that is connected.
struct Member {
    who: Author,
    /// The folder it works in.
    project: Option<PathBuf>,
}

impl Drop for Session {
    fn drop(&mut self) {
        if let Some(engine) = self.engine.upgrade() {
            engine.leave(&self.author);
        }
    }
}

/// Hears of everything that happens, until this is dropped.
#[derive(Debug)]
pub struct Listening {
    number: u64,
    engine: Weak<Shared>,
}

impl Drop for Listening {
    fn drop(&mut self) {
        if let Some(engine) = self.engine.upgrade() {
            lock(&engine.listeners).retain(|(number, _)| *number != self.number);
        }
    }
}

impl Engine {
    /// Starts looking after designs. With a clock that is stopped, nothing
    /// happens by itself: [`tend`](Self::tend) does what is due.
    ///
    /// # Errors
    ///
    /// Says when Zoba runs already, or its folder can't be used.
    pub fn start(places: Places, clock: Clock) -> Result<Self, EngineError> {
        let path = places.data.join("running");
        let disk = |error| EngineError::Disk(path.clone(), error);
        fs::create_dir_all(&places.data).map_err(disk)?;
        let running = File::create(&path).map_err(disk)?;
        running.try_lock().map_err(|error| match error {
            TryLockError::WouldBlock => EngineError::Running,
            TryLockError::Error(error) => disk(error),
        })?;
        let runs = !clock.is_stopped();
        let shared = Arc::new(Shared {
            places,
            clock,
            _running: running,
            designs: Mutex::default(),
            opening: Mutex::default(),
            filing: Mutex::default(),
            linking: Mutex::default(),
            agents: Mutex::default(),
            listeners: Mutex::default(),
            front: Mutex::default(),
            looked_for_libraries: Mutex::default(),
            bell: Arc::default(),
        });
        if runs {
            let bell = Arc::clone(&shared.bell);
            let engine = Arc::downgrade(&shared);
            thread::Builder::new()
                .name("keeper".to_owned())
                .spawn(move || {
                    while let Some(engine) = engine.upgrade() {
                        let wait = engine.tend();
                        drop(engine);
                        bell.wait(wait);
                    }
                })
                .map_err(disk)?;
        }
        Ok(Self(shared))
    }

    /// Does what is due in every open design. Says how long nothing more is.
    #[expect(clippy::must_use_candidate, reason = "it is done either way")]
    pub fn tend(&self) -> Option<Duration> {
        self.0.tend()
    }

    /// Opens a design, or joins the others who have it open.
    ///
    /// # Errors
    ///
    /// Says why it can't be opened.
    pub fn open(&self, path: &Path, by: &Author) -> Result<Design, EngineError> {
        let path = real(path).map_err(|error| cannot_read(path, error))?;
        let opening = lock(&self.0.opening);
        let design = self.0.open_at(&path)?;
        let was_open = design.is_wanted(Some(&Author::Zoba));
        let is_new = design.hold(by.key());
        if is_new {
            let known = Known {
                path: design.path(),
                name: Arc::clone(design.now().doc.name()),
                opened: self.0.clock.now(),
                is_left_out: false,
            };
            // Without that it is only missing from the ones there were.
            let _ = rooms::remember(&design.room(), &known);
        }
        drop(opening);
        // From here on, it hears what others change. Somebody who has it open
        // already hasn't seen anything new by opening it again.
        if is_new {
            design.look(by);
        }
        if !was_open {
            self.0.tell(&Event::Opened(design.clone()));
        }
        Ok(design)
    }

    /// Makes a new design with one empty page. The file's name gets its
    /// ending if it has none, and its folder is made if it isn't there.
    ///
    /// # Errors
    ///
    /// Says why it can't be made, such as when there is a file already.
    pub fn create(
        &self,
        path: &Path,
        name: Option<&str>,
        by: &Author,
    ) -> Result<Design, EngineError> {
        let title = name.map_or_else(|| title_of(path), str::to_owned);
        let mut ids = IdMaker::default();
        let id = ids.next(|_| false);
        let page = ids.next(|taken| taken == id);
        self.add(path, &Document::new(&title, id, page), by)
    }

    /// Makes a new file for a design that was made elsewhere, such as one
    /// that is imported.
    ///
    /// # Errors
    ///
    /// Says why it can't be made, such as when there is a file already.
    pub fn add(&self, path: &Path, doc: &Document, by: &Author) -> Result<Design, EngineError> {
        let mut path = path.to_owned();
        if path.extension().is_none_or(|ending| ending != "zob") {
            path.add_extension("zob");
        }
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder)
                .map_err(|error| EngineError::Disk(folder.to_owned(), error))?;
        }
        let content = zoba_file::write(&doc.to_file(|_| true));
        Disk::create(&path, content.as_bytes()).map_err(|error| match error.kind() {
            io::ErrorKind::AlreadyExists => EngineError::Taken(path.clone()),
            _ => EngineError::Disk(path.clone(), error),
        })?;
        self.open(&path, by)
    }

    /// Closes a design for somebody. It stays open for the others. The last
    /// one to close it saves it.
    ///
    /// # Errors
    ///
    /// Says why it can't be saved. Then it stays open.
    pub fn close(&self, design: &Design, by: &Author) -> Result<(), Trouble> {
        if !design.is_wanted(Some(by)) && !design.is_saved() {
            design.save_quietly()?;
        }
        self.abandon(design, by);
        Ok(())
    }

    /// Closes a design for somebody, even when it can't be saved. What isn't
    /// in the file then is in its history, and comes back when it is opened
    /// again.
    pub fn abandon(&self, design: &Design, by: &Author) {
        design.release(by.key());
        design.forget(by);
        self.0.sweep();
    }

    /// What its clock says, in milliseconds since 1970.
    #[must_use]
    pub fn now(&self) -> i64 {
        self.0.clock.now()
    }

    /// Where it keeps things.
    #[must_use]
    pub fn places(&self) -> &Places {
        &self.0.places
    }

    /// The designs somebody has open, in the order they were opened. Those
    /// that are only open as a library aren't among them.
    #[must_use]
    pub fn designs(&self) -> Vec<Design> {
        let mut all = self.0.designs();
        all.retain(|design| design.is_wanted(Some(&Author::Zoba)));
        all
    }

    /// The designs that were open before and are still there, the latest
    /// first. Those that somebody has [left out](Self::leave_out) aren't among
    /// them.
    #[must_use]
    pub fn recent(&self) -> Vec<Known> {
        rooms::recent(&self.0.places.history())
    }

    /// Lets an agent in. When there is one of that name already, this one
    /// gets a number.
    #[must_use]
    pub fn join(&self, name: &str) -> Session {
        self.join_from(name, None)
    }

    /// The same for one that works in a project, which is a folder.
    #[must_use]
    pub fn join_from(&self, name: &str, project: Option<&Path>) -> Session {
        let mut agents = lock(&self.0.agents);
        let is_taken = |name: &str| agents.iter().any(|agent| agent.who.to_string() == name);
        let mut own = name.to_owned();
        let mut count = 1;
        while is_taken(&own) {
            count += 1;
            own = format!("{name} {count}");
        }
        let author = Author::Agent {
            name: own.into(),
            session: IdMaker::default().next(|_| false).as_str().into(),
        };
        agents.push(Member {
            who: author.clone(),
            project: project.map(Path::to_owned),
        });
        drop(agents);
        self.0.tell(&Event::Joined(author.clone()));
        Session {
            author,
            engine: Arc::downgrade(&self.0),
        }
    }

    /// The agents that are connected.
    #[must_use]
    pub fn agents(&self) -> Vec<Author> {
        let agents = lock(&self.0.agents);
        agents.iter().map(|agent| agent.who.clone()).collect()
    }

    /// The folder an agent works in, when it said so.
    #[must_use]
    pub fn project_of(&self, who: &Author) -> Option<PathBuf> {
        let agents = lock(&self.0.agents);
        let own = agents.iter().find(|agent| agent.who == *who);
        own.and_then(|agent| agent.project.clone())
    }

    /// The design the user is looking at.
    #[must_use]
    pub fn front(&self) -> Option<Design> {
        lock(&self.0.front).clone()
    }

    /// Notes which design the user is looking at.
    pub fn set_front(&self, design: Option<&Design>) {
        *lock(&self.0.front) = design.cloned();
    }

    /// Calls `hear` for everything that happens, on the thread where it
    /// does. It should be quick, because that thread waits for it.
    #[must_use]
    pub fn listen(&self, hear: impl Fn(&Event) + Send + Sync + 'static) -> Listening {
        let mut listeners = lock(&self.0.listeners);
        let number = listeners.last().map_or(0, |(number, _)| number + 1);
        listeners.push((number, Arc::new(hear)));
        Listening {
            number,
            engine: Arc::downgrade(&self.0),
        }
    }

    /// Saves, backs up and closes everything. Gives what couldn't be saved.
    /// That comes back when it is opened again.
    #[must_use]
    pub fn shut_down(&self) -> Vec<(PathBuf, Trouble)> {
        let designs = std::mem::take(&mut *lock(&self.0.designs));
        *lock(&self.0.front) = None;
        designs
            .iter()
            .filter_map(|design| {
                let done = design.finish(self.0.places.backups.as_deref());
                self.0.tell(&Event::Closed(design.clone()));
                done.err().map(|trouble| (design.path(), trouble))
            })
            .collect()
    }
}

fn cannot_read(path: &Path, error: io::Error) -> EngineError {
    if error.kind() == io::ErrorKind::NotFound {
        EngineError::Missing(path.to_owned())
    } else {
        EngineError::Disk(path.to_owned(), error)
    }
}

impl Shared {
    fn designs(&self) -> Vec<Design> {
        lock(&self.designs).clone()
    }

    pub fn tell(&self, event: &Event) {
        let all: Vec<Listener> = lock(&self.listeners)
            .iter()
            .map(|(_, hear)| Arc::clone(hear))
            .collect();
        for hear in all {
            hear(event);
        }
    }

    fn tend(self: &Arc<Self>) -> Option<Duration> {
        let designs = self.designs();
        let backups = self.places.backups.as_deref();
        let next = designs.iter().map(|design| design.tend(backups)).min()?;
        self.look_for_libraries(&designs);
        Some(Duration::from_millis(next.unsigned_abs()))
    }

    /// Opens the design at a path. Whoever calls this has `opening`. Nobody
    /// hears of it before somebody has it.
    fn open_at(self: &Arc<Self>, path: &Path) -> Result<Design, EngineError> {
        let known = self.designs().into_iter();
        if let Some(design) = known.into_iter().find(|design| design.is_at(path)) {
            return Ok(design);
        }
        let (disk, bytes) = Disk::read(path).map_err(|error| cannot_read(path, error))?;
        let hash: Arc<str> = digest(&bytes).into();
        let text = text(bytes);
        if has_conflict(&text) {
            return Err(EngineError::Conflict(path.to_owned()));
        }
        let reading =
            zoba_file::read(&text).map_err(|why| EngineError::NotZob(path.to_owned(), why))?;
        if reading.file.header.version > zoba_file::VERSION {
            return Err(EngineError::Newer(path.to_owned()));
        }
        let doc = Document::from_file(reading.file);
        let now = self.clock.now();
        let room = rooms::room(&self.places.history(), doc.id(), path);
        // What can't be tidied now can be another time.
        disk.sweep();
        let _ = tidy(&room, now);
        let _ = rooms::follow(&room, path, doc.name(), now);
        let (state, more) = State::open(&room, doc, hash, now);
        let mut notices: Vec<Notice> = reading.problems.into_iter().map(Notice::Problem).collect();
        notices.extend(more);
        let design = Design::new(
            Arc::downgrade(self),
            self.clock.clone(),
            disk,
            &room,
            (state, notices),
        );
        lock(&self.designs).push(design.clone());
        self.find_libraries(&design);
        self.bell.ring();
        Ok(design)
    }

    /// Opens the designs behind a design's libraries. Whoever calls this has
    /// `opening`.
    fn find_libraries(self: &Arc<Self>, design: &Design) {
        let doc = design.now().doc;
        let path = design.path();
        let folder = path.parent().unwrap_or(&path);
        let mut found = Vec::new();
        let mut missing = Vec::new();
        for library in doc.libraries() {
            let at = folder.join(&*library.file);
            let opened = real(&at)
                .map_err(|error| cannot_read(&at, error))
                .and_then(|at| self.open_at(&at));
            match opened {
                Ok(other) => found.push((Arc::clone(&library.name), other)),
                Err(error) => {
                    let why = error.to_string().into();
                    missing.push(Trouble::Library(Arc::clone(&library.name), why));
                }
            }
        }
        let had = !design.libraries().is_empty();
        let has = !found.is_empty();
        design.set_libraries(found, missing);
        if had || has {
            self.relink(design, true);
        }
    }

    /// Tries libraries again that couldn't be opened, now and then.
    fn look_for_libraries(self: &Arc<Self>, designs: &[Design]) {
        let now = self.clock.now();
        let mut looked = lock(&self.looked_for_libraries);
        if *looked + LOOK_FOR_LIBRARIES > now {
            return;
        }
        *looked = now;
        drop(looked);
        for design in designs
            .iter()
            .filter(|design| design.has_missing_libraries())
        {
            let _opening = lock(&self.opening);
            self.find_libraries(design);
        }
    }

    /// Tells everyone about a change, and passes it on to the designs that
    /// use this one as a library.
    pub fn changed(self: &Arc<Self>, design: &Design, made: &Made) {
        self.tell(&Event::Changed {
            design: design.clone(),
            revision: made.note.revision,
            by: made.note.by.clone(),
        });
        self.bell.ring();
        if made.delta.changes_libraries() {
            let opening = lock(&self.opening);
            self.find_libraries(design);
            drop(opening);
            self.sweep();
        } else {
            self.relink(design, false);
        }
    }

    /// Gives every design that uses this one its libraries as they are now.
    /// `itself` too, when it has other libraries than before.
    fn relink(&self, changed: &Design, itself: bool) {
        let _linking = lock(&self.linking);
        for design in self.designs() {
            let mut used = Vec::new();
            for (_, library) in design.libraries() {
                gather(&library, &mut used);
            }
            if used.contains(changed) || (itself && design == *changed) {
                design.link(links(&design, &mut vec![design.clone()]));
            }
        }
    }

    /// Closes the designs that nobody has open and that no open design uses.
    fn sweep(&self) {
        let _opening = lock(&self.opening);
        let mut used = Vec::new();
        for design in self.designs() {
            if design.is_wanted(None) {
                gather(&design, &mut used);
            }
        }
        let mut designs = lock(&self.designs);
        let (kept, gone) = designs.drain(..).partition(|design| used.contains(design));
        *designs = kept;
        drop(designs);
        let gone: Vec<Design> = gone;
        for design in gone {
            // What can't be saved comes back from its history.
            let _ = design.finish(self.places.backups.as_deref());
            let mut front = lock(&self.front);
            if front.as_ref() == Some(&design) {
                *front = None;
            }
            drop(front);
            self.tell(&Event::Closed(design));
        }
    }

    fn leave(&self, author: &Author) {
        lock(&self.agents).retain(|agent| agent.who != *author);
        for design in self.designs() {
            design.release(author.key());
            design.forget(author);
        }
        self.sweep();
        self.tell(&Event::Left(author.clone()));
    }
}

/// A design and everything it uses, each once. Libraries can use each other.
fn gather(design: &Design, all: &mut Vec<Design>) {
    if all.contains(design) {
        return;
    }
    all.push(design.clone());
    for (_, library) in design.libraries() {
        gather(&library, all);
    }
}

/// The libraries of a design as they are now, with theirs. One that is on the
/// way there already is left out, or this would never end.
fn links(design: &Design, inside: &mut Vec<Design>) -> Arc<LibraryDocs> {
    let mut all = LibraryDocs::new();
    for (name, library) in design.libraries() {
        if inside.contains(&library) {
            continue;
        }
        inside.push(library.clone());
        let mut doc = library.now().doc;
        doc.link(links(&library, inside));
        inside.pop();
        all.insert(name, doc.into());
    }
    all.into()
}

#[cfg(test)]
#[path = "engine_tests.rs"]
mod tests;
