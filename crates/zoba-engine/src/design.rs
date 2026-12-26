//
//  Zoba
//  design.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! An open design and its file.
//!
//! Whoever works on a design has one of these, and all of them are the same
//! design. Nothing here waits for the disk except saving, so agents and the
//! person in front of the window never hold each other up.

use std::{
    collections::BTreeSet,
    fmt,
    io::ErrorKind,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, MutexGuard, PoisonError, Weak},
};

use zoba_doc::{Document, Draft, LibraryDocs};
use zoba_file::{Id, Name};

use crate::{
    Author, Clock, Done, Edit, EngineError, Event, Made, Moment, News, Notice, Selection, Stopped,
    Trouble, Undone, Worker,
    backup::Backups,
    disk::{Disk, Look, move_new, patiently, real, settle},
    engine::Shared,
    log::Mark,
    recorder::Base,
    rooms,
    shelf::{digest, text},
    state::State,
    trouble::Troubles,
};

/// How long after the last change a design is saved.
const SAVE_AFTER: i64 = 2_000;
/// And how long at most, while changes keep coming.
const SAVE_WITHIN: i64 = 10_000;
/// How long to wait after a save went wrong.
const TRY_AGAIN: i64 = 10_000;
/// How often to look whether another program changed the file.
const LOOK_EVERY: i64 = 2_000;
/// How often at most a design is copied to iCloud Drive.
const BACK_UP_EVERY: i64 = 600_000;
/// How often an edit is made again because the design changed meanwhile.
const TRIES: usize = 5;

pub(crate) fn lock<T: ?Sized>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// An open design. Every clone is the same one.
#[derive(Clone)]
pub struct Design(pub(crate) Arc<Open>);

impl PartialEq for Design {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Eq for Design {}

impl fmt::Debug for Design {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Design({})", self.path().display())
    }
}

/// Why an edit wasn't made.
#[derive(Clone, Debug)]
pub enum NotMade<E> {
    /// It didn't work out by itself.
    Failed(E),
    /// It would have undone what others did.
    Stopped(Stopped),
}

/// How much a save may do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Saving {
    /// By itself. A file that is gone stays gone.
    Quietly,
    /// Somebody asked for it, so a file that is gone is put back.
    Asked,
    /// Whatever another program wrote to the file is written over.
    Over,
}

/// What there is to an open design besides its layers.
struct Desk {
    /// The keys of the authors who have it open.
    users: BTreeSet<Arc<str>>,
    notices: Vec<Notice>,
    troubles: Troubles,
    selection: Selection,
    workers: Vec<Worker>,
    libraries: Vec<(Name, Design)>,
    backups: Backups,
    /// When the file was last written, in milliseconds since 1970.
    saved: i64,
    /// When the file was last looked at.
    looked: i64,
    /// When a save last went wrong.
    failed: Option<i64>,
}

/// Something to tell once nothing is locked any more. Whoever listens may
/// want to use the design.
enum Later {
    Made(Made),
    Tell(Event),
}

pub(crate) struct Open {
    id: Id,
    pub(crate) clock: Clock,
    engine: Weak<Shared>,
    /// Never waits for the disk, except to write a line of the log.
    pub(crate) state: Mutex<State>,
    /// The file. Whoever reads or writes it has this, and takes it before
    /// `state`.
    disk: Mutex<Disk>,
    path: Mutex<PathBuf>,
    desk: Mutex<Desk>,
}

impl Design {
    pub(crate) fn new(
        engine: Weak<Shared>,
        clock: Clock,
        disk: Disk,
        room: &Path,
        (state, notices): (State, Vec<Notice>),
    ) -> Self {
        let looked = clock.now();
        let saved = disk.modified();
        Self(Arc::new(Open {
            id: state.now().doc.id(),
            clock,
            engine,
            path: Mutex::new(disk.path().to_owned()),
            state: Mutex::new(state),
            disk: Mutex::new(disk),
            desk: Mutex::new(Desk {
                users: BTreeSet::new(),
                notices,
                troubles: Troubles::default(),
                selection: Selection::default(),
                workers: Vec::new(),
                libraries: Vec::new(),
                backups: Backups::of(room),
                saved,
                looked,
                failed: None,
            }),
        }))
    }

    /// The design's own ID.
    #[must_use]
    pub fn id(&self) -> Id {
        self.0.id
    }

    /// Where its file is.
    #[must_use]
    pub fn path(&self) -> PathBuf {
        lock(&self.0.path).clone()
    }

    /// The design as it is now.
    #[must_use]
    pub fn now(&self) -> Moment {
        lock(&self.0.state).now().clone()
    }

    /// Makes an edit. `make` gives the design with the change. It runs again
    /// when somebody changed the same thing in the meantime.
    ///
    /// # Errors
    ///
    /// Gives what `make` says is wrong, or says what the edit would have
    /// undone.
    pub fn edit<E>(
        &self,
        by: &Author,
        what: &str,
        mut make: impl FnMut(&Moment) -> Result<Document, E>,
    ) -> Result<Done, NotMade<E>> {
        let what: Arc<str> = what.into();
        self.edit_as(by, |from| Ok((make(from)?, Arc::clone(&what))))
    }

    /// Makes an edit whose name depends on what it turns out to do. `make`
    /// gives the design with the change, and what it did in a few words.
    ///
    /// # Errors
    ///
    /// As [`Self::edit`].
    pub fn edit_as<E>(
        &self,
        by: &Author,
        mut make: impl FnMut(&Moment) -> Result<(Document, Arc<str>), E>,
    ) -> Result<Done, NotMade<E>> {
        self.edit_part(by, None, &mut make)
    }

    /// Makes an edit that belongs to an earlier one of the same author, such
    /// as a picture that took a while to make. It is taken back together with
    /// that one.
    ///
    /// # Errors
    ///
    /// As [`Self::edit`].
    pub fn edit_part<E>(
        &self,
        by: &Author,
        part_of: Option<u64>,
        mut make: impl FnMut(&Moment) -> Result<(Document, Arc<str>), E>,
    ) -> Result<Done, NotMade<E>> {
        let mut tries = 1;
        loop {
            let from = self.now();
            let (doc, what) = make(&from).map_err(NotMade::Failed)?;
            let edit = Edit {
                from,
                doc,
                what,
                group: None,
                part_of,
            };
            match self.commit(by, &edit) {
                Err(Stopped::Stale) if tries < TRIES => tries += 1,
                done => return done.map_err(NotMade::Stopped),
            }
        }
    }

    /// Makes an edit that is ready.
    ///
    /// # Errors
    ///
    /// Says what it would have undone, or that it has to be made again.
    pub fn commit(&self, by: &Author, edit: &Edit) -> Result<Done, Stopped> {
        let now = self.0.clock.now();
        let done = lock(&self.0.state).commit(by, edit, now)?;
        self.made(done.made.as_ref());
        Ok(done)
    }

    /// Tells everyone about a change.
    fn made(&self, made: Option<&Made>) {
        if let (Some(engine), Some(made)) = (self.0.engine.upgrade(), made) {
            engine.changed(self, made);
        }
    }

    fn tell(&self, event: &Event) {
        if let Some(engine) = self.0.engine.upgrade() {
            engine.tell(event);
        }
    }

    /// What others changed since an agent last looked. From now on it knows.
    #[expect(clippy::must_use_candidate, reason = "it is done either way")]
    pub fn look(&self, by: &Author) -> Option<News> {
        lock(&self.0.state).look(by)
    }

    /// Takes back an author's last step. The user's own always goes, and an
    /// agent's leaves what others have changed since.
    #[expect(clippy::must_use_candidate, reason = "it is done either way")]
    pub fn undo(&self, by: &Author) -> Option<Undone> {
        let now = self.0.clock.now();
        let undone = lock(&self.0.state).undo(by, now);
        self.undone(undone)
    }

    /// Makes the author's last step again that was taken back.
    #[expect(clippy::must_use_candidate, reason = "it is done either way")]
    pub fn redo(&self, by: &Author) -> Option<Undone> {
        let now = self.0.clock.now();
        let undone = lock(&self.0.state).redo(by, now);
        self.undone(undone)
    }

    /// Takes back somebody else's last step.
    #[expect(clippy::must_use_candidate, reason = "it is done either way")]
    pub fn take_back(&self, by: &Author, whose: &Author) -> Option<Undone> {
        let now = self.0.clock.now();
        let undone = lock(&self.0.state).take_back(by, whose, now);
        self.undone(undone)
    }

    /// Tells everyone what was taken back. Nothing may be locked here.
    fn undone(&self, undone: Option<Undone>) -> Option<Undone> {
        self.made(undone.as_ref().map(|undone| &undone.made));
        undone
    }

    /// What an author's next undo and next redo are about.
    #[must_use]
    pub fn next_steps(&self, by: &Author) -> [Option<Arc<str>>; 2] {
        lock(&self.0.state).next_steps(by)
    }

    /// Whether the file has everything.
    #[must_use]
    pub fn is_saved(&self) -> bool {
        lock(&self.0.state).is_saved()
    }

    /// When its file was last written, in milliseconds since 1970.
    #[must_use]
    pub fn saved_at(&self) -> i64 {
        lock(&self.0.desk).saved
    }

    /// When it was last copied to iCloud Drive, in milliseconds since 1970.
    #[must_use]
    pub fn backed_up_at(&self) -> Option<i64> {
        lock(&self.0.desk).backups.made
    }

    /// Saves the design now. A file that was deleted is put back.
    ///
    /// # Errors
    ///
    /// Says why it can't be saved.
    pub fn save(&self) -> Result<(), Trouble> {
        self.save_as(Saving::Asked)
    }

    /// Saves the design, whatever another program has written to its file.
    ///
    /// # Errors
    ///
    /// Says why it can't be saved.
    pub fn save_over(&self) -> Result<(), Trouble> {
        self.save_as(Saving::Over)
    }

    /// Gives its file another name or place, and saves it there. Everything
    /// that is known about it goes along. A file that is there is replaced.
    ///
    /// # Errors
    ///
    /// Says why it can't be moved.
    pub fn move_to(&self, to: &Path) -> Result<(), Trouble> {
        self.save()?;
        let moved = self.move_file(to, |from, to| {
            match patiently(|| std::fs::rename(from, to)) {
                Err(error) if error.kind() == ErrorKind::CrossesDevices => {
                    std::fs::copy(from, to)?;
                    // It is in both places if the old one can't be removed.
                    let _ = std::fs::remove_file(from);
                    Ok(())
                }
                done => done,
            }
        });
        moved.map_err(|error| Trouble::Unsaved(error.to_string().into()))
    }

    /// The same, but a file that is there already stays, and so does this one.
    pub(crate) fn move_to_new(&self, to: &Path) -> Result<(), EngineError> {
        let saved = self.save();
        saved.map_err(|trouble| EngineError::Unsaved(self.path(), trouble))?;
        let moved = self.move_file(to, move_new);
        moved.map_err(|error| match error.kind() {
            ErrorKind::AlreadyExists => EngineError::Taken(to.to_owned()),
            _ => EngineError::Disk(self.path(), error),
        })
    }

    fn move_file(
        &self,
        to: &Path,
        go: impl FnOnce(&Path, &Path) -> std::io::Result<()>,
    ) -> std::io::Result<()> {
        let mut disk = lock(&self.0.disk);
        let from = disk.path().to_owned();
        go(&from, to)?;
        let to = real(to).unwrap_or_else(|_| to.to_owned());
        (*disk, _) = Disk::read(&to)?;
        self.follow(&mut disk, to.clone());
        drop(disk);
        self.go_along(&from, &to);
        self.tell(&Event::Moved(self.clone()));
        Ok(())
    }

    /// Changes what the design says about where it is, after its file was
    /// moved. Its libraries are named from the folder it is in. And when it is
    /// called what its file was, it is called what that is now.
    fn go_along(&self, old: &Path, new: &Path) {
        let [before, after] = [old, new].map(title_of);
        let folders = old.parent().zip(new.parent());
        let folders = folders.filter(|(old, new)| old != new);
        for _ in 0..TRIES {
            let from = self.now();
            let mut draft = Draft::new(&from.doc);
            if let Some((old, new)) = folders {
                for library in from.doc.libraries() {
                    let file = zoba_file::absolute(old, &library.file);
                    let file = zoba_file::relative(new, &file);
                    // It is one of its own, so it is there.
                    let _ = draft.move_library(&library.name, &file);
                }
            }
            if **from.doc.name() == *before {
                draft.rename(&after);
            }
            let what = match folders {
                Some(_) => "Moved the file",
                None => "Renamed the file",
            };
            let edit = Edit {
                doc: draft.finish().0,
                from,
                what: what.into(),
                group: None,
                part_of: None,
            };
            if !matches!(self.commit(&Author::Zoba, &edit), Err(Stopped::Stale)) {
                break;
            }
        }
        self.note_down();
    }

    /// Notes in its folder where it is, and what it is called.
    fn note_down(&self) {
        let name = Arc::clone(self.now().doc.name());
        // Without that it is found again when it is opened.
        let _ = rooms::follow(&self.room(), &self.path(), &name, self.0.clock.now());
    }

    /// Saves the design, but doesn't put a file back that was deleted.
    pub(crate) fn save_quietly(&self) -> Result<(), Trouble> {
        self.save_as(Saving::Quietly)
    }

    fn save_as(&self, how: Saving) -> Result<(), Trouble> {
        let mut later = Vec::new();
        let mut disk = lock(&self.0.disk);
        let done = self.save_to(&mut disk, how, &mut later);
        drop(disk);
        self.report(done.as_ref().err());
        self.tell_all(later);
        done
    }

    fn save_to(&self, disk: &mut Disk, how: Saving, later: &mut Vec<Later>) -> Result<(), Trouble> {
        for _ in 0..TRIES {
            self.look_at(disk, how, later)?;
            if self.write(disk, how, later)? {
                return Ok(());
            }
        }
        Err(Trouble::Unsaved("another program keeps writing it".into()))
    }

    fn tell_all(&self, later: Vec<Later>) {
        for one in later {
            match one {
                Later::Made(made) => self.made(Some(&made)),
                Later::Tell(event) => self.tell(&event),
            }
        }
    }

    /// Looks at what other programs did to the file, and takes that in.
    fn look_at(&self, disk: &mut Disk, how: Saving, later: &mut Vec<Later>) -> Result<(), Trouble> {
        lock(&self.0.desk).looked = self.0.clock.now();
        match disk.look() {
            Look::Moved(path) => {
                self.follow(disk, path);
                later.push(Later::Tell(Event::Moved(self.clone())));
                Ok(())
            }
            Look::Gone if how == Saving::Quietly => Err(Trouble::Gone),
            Look::Changed => self.take_in(disk, how, later),
            Look::Same | Look::Gone => Ok(()),
        }
    }

    fn follow(&self, disk: &mut Disk, path: PathBuf) {
        disk.follow(path.clone());
        let mut state = lock(&self.0.state);
        state.recorder.follow(self.0.id, &path);
        drop(state);
        *lock(&self.0.path) = path;
        self.note_down();
    }

    /// Reads a file that another program wrote.
    fn take_in(&self, disk: &mut Disk, how: Saving, later: &mut Vec<Later>) -> Result<(), Trouble> {
        let unreadable = |why: String| Trouble::Unreadable(why.into());
        let (new, bytes) =
            Disk::read(disk.path()).map_err(|error| unreadable(error.to_string()))?;
        let hash: Arc<str> = digest(&bytes).into();
        if how == Saving::Over || *lock(&self.0.state).file.hash == *hash {
            *disk = new;
            return Ok(());
        }
        let doc = {
            let text = text(bytes);
            if has_conflict(&text) {
                return Err(unreadable("git left a conflict in it".to_owned()));
            }
            let reading = zoba_file::read(&text).map_err(|error| unreadable(error.to_string()))?;
            if reading.file.header.version > zoba_file::VERSION {
                return Err(unreadable("a newer Zoba wrote it".to_owned()));
            }
            let problems = reading.problems.into_iter().map(Notice::Problem);
            lock(&self.0.desk).notices.extend(problems);
            Document::from_file(reading.file)
        };
        *disk = new;
        let now = self.0.clock.now();
        let mut state = lock(&self.0.state);
        let before = state.now().revision;
        let notice = state.merge(doc, hash, now);
        later.extend(state.since(before).cloned().map(Later::Made));
        drop(state);
        lock(&self.0.desk).notices.extend(notice);
        Ok(())
    }

    /// Writes the file. Says whether it was written, because another program
    /// may have been first.
    fn write(&self, disk: &mut Disk, how: Saving, later: &mut Vec<Later>) -> Result<bool, Trouble> {
        let missing = disk.look() == Look::Gone;
        let force = missing || how == Saving::Over;
        let mut state = lock(&self.0.state);
        if state.is_saved() && !force {
            return Ok(true);
        }
        let Moment { revision, doc } = state.now().clone();
        let fresh = state.fresh().clone();
        let bases = state.recorder.bases();
        let there = Arc::clone(&state.file.hash);
        drop(state);

        // What the file was before is in the history before it is replaced.
        self.write_bases(bases);
        let used = doc.references().assets;
        let file = doc.to_file(|id| used.contains(id) || fresh.contains(id));
        let content = zoba_file::write(&file);
        let hash: Arc<str> = digest(content.as_bytes()).into();
        if hash != there || force {
            let mark = Mark {
                revision,
                hash: Arc::clone(&hash),
            };
            lock(&self.0.state).saving(mark, self.0.clock.now());
            self.settle_log();
            if !force && disk.look() != Look::Same {
                return Ok(false);
            }
            disk.replace(content.as_bytes())
                .map_err(|error| Trouble::Unsaved(error.to_string().into()))?;
        }
        lock(&self.0.state).given(doc, hash, revision, self.0.clock.now());
        lock(&self.0.desk).saved = self.0.clock.now();
        later.push(Later::Tell(Event::Saved(self.clone())));
        Ok(true)
    }

    fn write_bases(&self, bases: Vec<Base>) {
        for base in bases {
            if let Err(error) = base.write() {
                lock(&self.0.state).recorder.keep_base(base, &error);
            }
        }
    }

    /// Brings the log to the disk, so it survives a power cut.
    fn settle_log(&self) {
        let file = lock(&self.0.state).recorder.unsettled();
        if let Some(file) = file {
            // A disk that can't promise this still has the log.
            let _ = settle(&file);
        }
    }

    /// Notes how the last look at the file, or the last save, went.
    fn report(&self, trouble: Option<&Trouble>) {
        let mut desk = lock(&self.0.desk);
        desk.failed = trouble.map(|_| self.0.clock.now());
        self.change_troubles(desk, |troubles| troubles.file = trouble.cloned());
    }

    fn change_troubles(&self, mut desk: MutexGuard<'_, Desk>, change: impl FnOnce(&mut Troubles)) {
        let before = desk.troubles.clone();
        change(&mut desk.troubles);
        let changed = desk.troubles != before;
        drop(desk);
        if changed {
            self.tell(&Event::Trouble(self.clone()));
        }
    }

    /// Everything that is wrong with it right now.
    #[must_use]
    pub fn troubles(&self) -> Vec<Trouble> {
        lock(&self.0.desk).troubles.all()
    }

    /// What there is to tell about how it was opened, or was changed by
    /// another program. Each thing is told once.
    #[must_use]
    pub fn notices(&self) -> Vec<Notice> {
        std::mem::take(&mut lock(&self.0.desk).notices)
    }

    /// Does what is due: writing the log's whole versions, saving, looking at
    /// the file and backing up. Says in how many milliseconds to come again.
    pub(crate) fn tend(&self, backups: Option<&Path>) -> i64 {
        let now = self.0.clock.now();
        let mut state = lock(&self.0.state);
        let bases = state.recorder.bases();
        drop(state);
        self.write_bases(bases);
        self.settle_log();

        let waiting = {
            let mut state = lock(&self.0.state);
            state.mend(now);
            let trouble = state.recorder.trouble();
            let trouble = trouble.map(|why| Trouble::NoHistory(why.into()));
            let waiting = state.waiting();
            drop(state);
            self.change_troubles(lock(&self.0.desk), |troubles| troubles.history = trouble);
            waiting
        };
        let (looked, failed) = {
            let desk = lock(&self.0.desk);
            (desk.looked, desk.failed)
        };
        let save_at = waiting.map(|(first, last)| {
            let due = (last + SAVE_AFTER).min(first + SAVE_WITHIN);
            failed.map_or(due, |failed| due.max(failed + TRY_AGAIN))
        });
        if save_at.is_some_and(|due| due <= now) {
            // What goes wrong is noted, and tried again.
            let _ = self.save_quietly();
        } else if looked + LOOK_EVERY <= now {
            let mut later = Vec::new();
            let mut disk = lock(&self.0.disk);
            let looked = self.look_at(&mut disk, Saving::Quietly, &mut later);
            drop(disk);
            self.tell_all(later);
            let mut desk = lock(&self.0.desk);
            // A file that can be read may still not be written.
            let unsaved = matches!(desk.troubles.file, Some(Trouble::Unsaved(_)));
            if looked.is_err() || !unsaved {
                let failed = desk.failed;
                desk.failed = failed.filter(|_| looked.is_err());
                self.change_troubles(desk, |troubles| troubles.file = looked.err());
            }
        }
        if let Some(root) = backups {
            self.back_up(root, BACK_UP_EVERY);
        }
        if waiting.is_some() { 500 } else { LOOK_EVERY }
    }

    /// Copies the design to iCloud Drive, when it has changed since the last
    /// copy and that is long enough ago.
    pub(crate) fn back_up(&self, root: &Path, every: i64) {
        let now = self.0.clock.now();
        let mut backups = {
            let desk = lock(&self.0.desk);
            if now - desk.backups.at < every {
                return;
            }
            desk.backups.clone()
        };
        let (moment, room) = (self.now(), self.room());
        if moment.revision == 0 || backups.revision == Some(moment.revision) {
            return;
        }
        let path = self.path();
        let stem = path.file_stem().unwrap_or_default().to_string_lossy();
        let added = backups.add(root, &room, &stem, &moment, now);
        let trouble = added.err();
        // When it went wrong, it is tried again after as long.
        backups.at = now;
        let mut desk = lock(&self.0.desk);
        desk.backups = backups;
        self.change_troubles(desk, |troubles| {
            troubles.backup = trouble.map(|error| Trouble::NoBackup(error.to_string().into()));
        });
    }

    /// Finishes everything before the design is closed. What can't be saved
    /// is safe in the history.
    pub(crate) fn finish(&self, backups: Option<&Path>) -> Result<(), Trouble> {
        let done = self.save_quietly();
        let bases = lock(&self.0.state).recorder.bases();
        self.write_bases(bases);
        self.settle_log();
        if let Some(root) = backups {
            self.back_up(root, 0);
        }
        done
    }

    /// What the user has selected and is looking at.
    #[must_use]
    pub fn selection(&self) -> Selection {
        lock(&self.0.desk).selection.clone()
    }

    /// Notes what the user has selected and is looking at.
    pub fn select(&self, selection: Selection) {
        let mut desk = lock(&self.0.desk);
        if desk.selection == selection {
            return;
        }
        desk.selection = selection;
        drop(desk);
        self.tell(&Event::Selected(self.clone()));
    }

    /// Everybody who is working on something in it.
    #[must_use]
    pub fn workers(&self) -> Vec<Worker> {
        lock(&self.0.desk).workers.clone()
    }

    /// Notes what somebody is working on.
    pub fn work(&self, who: &Author, on: Vec<Id>, what: &str) {
        let mut desk = lock(&self.0.desk);
        desk.workers.retain(|worker| worker.who != *who);
        desk.workers.push(Worker {
            who: who.clone(),
            on,
            what: what.into(),
            at: self.0.clock.now(),
        });
        drop(desk);
        self.tell(&Event::Working(self.clone()));
    }

    /// Notes that somebody has stopped.
    pub fn rest(&self, who: &Author) {
        let mut desk = lock(&self.0.desk);
        let count = desk.workers.len();
        desk.workers.retain(|worker| worker.who != *who);
        let changed = desk.workers.len() != count;
        drop(desk);
        if changed {
            self.tell(&Event::Working(self.clone()));
        }
    }

    /// Notes who has it open.
    pub(crate) fn hold(&self, user: &str) -> bool {
        lock(&self.0.desk).users.insert(user.into())
    }

    /// Notes that somebody doesn't have it open any more.
    pub(crate) fn release(&self, user: &str) {
        lock(&self.0.desk).users.remove(user);
    }

    /// Notes that nobody has.
    pub(crate) fn release_all(&self) {
        lock(&self.0.desk).users.clear();
    }

    /// Whether anybody has it open besides this one.
    pub(crate) fn is_wanted(&self, besides: Option<&Author>) -> bool {
        let users = &lock(&self.0.desk).users;
        users
            .iter()
            .any(|user| besides.is_none_or(|besides| besides.key() != &**user))
    }

    /// Whether this author has it open.
    #[must_use]
    pub fn is_open_for(&self, who: &Author) -> bool {
        lock(&self.0.desk).users.contains(who.key())
    }

    pub(crate) fn forget(&self, who: &Author) {
        lock(&self.0.state).forget(who.key());
        self.rest(who);
    }

    /// The designs behind its libraries.
    pub(crate) fn libraries(&self) -> Vec<(Name, Design)> {
        lock(&self.0.desk).libraries.clone()
    }

    pub(crate) fn set_libraries(&self, all: Vec<(Name, Self)>, missing: Vec<Trouble>) {
        let mut desk = lock(&self.0.desk);
        desk.libraries = all;
        self.change_troubles(desk, |troubles| troubles.libraries = missing);
    }

    pub(crate) fn has_missing_libraries(&self) -> bool {
        !lock(&self.0.desk).troubles.libraries.is_empty()
    }

    pub(crate) fn link(&self, links: Arc<LibraryDocs>) {
        lock(&self.0.state).link(links);
        self.tell(&Event::Linked(self.clone()));
    }

    /// Whether this is the design at a path.
    pub(crate) fn is_at(&self, path: &Path) -> bool {
        *lock(&self.0.path) == *path || lock(&self.0.disk).is(path)
    }
}

/// What a file is called, without its ending.
pub(crate) fn title_of(path: &Path) -> String {
    let own = path.file_stem().unwrap_or_default();
    own.to_string_lossy().into_owned()
}

/// Whether git left both sides of a conflict in a file.
pub(crate) fn has_conflict(text: &str) -> bool {
    let has = |mark: &str| text.lines().any(|line| line.starts_with(mark));
    has("<<<<<<< ") && has(">>>>>>> ")
}

#[cfg(test)]
#[path = "design_tests.rs"]
mod tests;
