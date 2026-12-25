//
//  Zoba
//  state.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! An open design: the version everybody works on, what led to it, and what
//! each author knows of it.

use std::{
    collections::{BTreeSet, HashMap, HashSet, VecDeque},
    error::Error,
    fmt,
    path::Path,
    sync::Arc,
};

use zoba_doc::{Delta, Document, Kept, LibraryDocs, Removing, Wrote};
use zoba_file::{AssetId, Id, Problem};

use crate::{
    Author, Note, Turn,
    log::{Fit, Mark, Marks, Writer},
    past::Past,
    recorder::Recorder,
    steps::{AllSteps, Step},
    trouble::Listed,
};

/// How many changes stay in memory. Older ones are read from the log.
const RECENT: usize = 512;

/// How many parts of the log one undo looks through for the author's steps.
const LOOK_BACK: usize = 3;

/// A design at one version.
#[derive(Clone, Debug)]
pub struct Moment {
    /// The version, counted from when Zoba first saw the design.
    pub revision: u64,
    /// The design.
    pub doc: Document,
}

/// A change that somebody wants to make.
#[derive(Clone, Debug)]
pub struct Edit {
    /// The version it was made from.
    pub from: Moment,
    /// The design with the change.
    pub doc: Document,
    /// What it does, in a few words, such as "Added the bills list".
    pub what: Arc<str>,
    /// Changes in a row with the same group are taken back as one, such as
    /// the letters of a word.
    pub group: Option<Arc<str>>,
    /// The version it belongs to, when it comes later than the rest of what
    /// its author did, such as a picture that took a while to make. It is
    /// taken back together with that.
    pub part_of: Option<u64>,
}

/// A change that was made.
#[derive(Clone, Debug)]
pub struct Made {
    /// Who made it, when, and what it did.
    pub note: Note,
    /// Exactly what it changed.
    pub delta: Arc<Delta>,
}

/// How an edit went.
#[derive(Clone, Debug)]
pub struct Done {
    /// The design now.
    pub now: Moment,
    /// The change. `None` when the design was like that already.
    pub made: Option<Made>,
    /// What others changed since the author last looked.
    pub news: Option<News>,
}

/// What others changed since somebody last looked.
#[derive(Clone, Debug)]
pub struct News {
    /// The design as they last saw it.
    pub seen: Moment,
    /// The design now.
    pub now: Moment,
    /// The changes, oldest first. When there were very many, only the latest.
    pub changes: Vec<Made>,
}

/// Why an edit wasn't made. Nothing of it was.
#[derive(Clone, Debug)]
pub enum Stopped {
    /// Somebody changed the same thing while the edit was being made. It has
    /// to be made again from the design as it is now.
    Stale,
    /// It would have undone something its author didn't know about.
    Refused(Box<Refused>),
}

/// What an edit would have undone.
#[derive(Clone, Debug)]
pub struct Refused {
    /// Each thing, and who wrote it.
    pub clashes: Vec<Clash>,
    /// Everything that is new to the author. From now on they know it.
    pub news: Option<News>,
}

/// One thing that an edit would have undone.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Clash {
    /// What.
    pub what: Wrote,
    /// Who wrote it last.
    pub by: Option<Author>,
}

impl fmt::Display for Stopped {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self::Refused(refused) = self else {
            return f.write_str("the design changed while this edit was being made");
        };
        let clashes = Listed(&refused.clashes);
        write!(f, "this would undo what others did: {clashes}")
    }
}

impl fmt::Display for Clash {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.by {
            Some(by) => write!(f, "{} (changed by {by})", self.what),
            None => write!(f, "{}", self.what),
        }
    }
}

impl Error for Stopped {}

/// Something that was taken back, or made again.
#[derive(Clone, Debug)]
pub struct Undone {
    /// The design now.
    pub now: Moment,
    /// The change that did it. Its `what` is that of the change it is about.
    pub made: Made,
    /// What stayed as it is, because somebody changed it since.
    pub kept: Vec<Kept>,
}

/// Something worth telling about how a design was opened, or was changed by
/// another program.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Notice {
    /// A line of the file that couldn't be used as it was.
    Problem(Problem),
    /// This many changes weren't in the file when Zoba stopped. They are back.
    Recovered(usize),
    /// Another program changed the file. These things had also been changed
    /// in Zoba, and stayed that way. The other version is in the history.
    Merged(Vec<Kept>),
    /// The history was damaged. It starts again from the file.
    NewHistory,
}

impl fmt::Display for Notice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Problem(problem) => write!(f, "{problem}"),
            Self::Recovered(1) => {
                f.write_str("brought back 1 change that wasn't saved when Zoba stopped")
            }
            Self::Recovered(count) => write!(
                f,
                "brought back {count} changes that weren't saved when Zoba stopped"
            ),
            Self::Merged(kept) => write!(
                f,
                "another program changed the file as well. Kept as it was here: {}",
                Listed(kept)
            ),
            Self::NewHistory => {
                f.write_str("the history was damaged, so it starts again from the file")
            }
        }
    }
}

/// What the design's file holds.
#[derive(Clone, Debug)]
pub(crate) struct OnDisk {
    /// The version it is. `None` when another program wrote it, and it is
    /// only a part of the design now.
    pub revision: Option<u64>,
    pub doc: Document,
    pub hash: Arc<str>,
}

/// Which way to go through an author's steps.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Way {
    Undo,
    Redo,
}

#[derive(Debug)]
pub(crate) struct State {
    now: Moment,
    pub file: OnDisk,
    pub recorder: Recorder,
    /// Every change since the start of the oldest part that was read.
    notes: Vec<Note>,
    /// The version that part starts from.
    oldest: u64,
    steps: AllSteps,
    recent: VecDeque<Made>,
    /// The design as each agent last saw it.
    seen: HashMap<Arc<str>, Moment>,
    /// The group of each author's last change, and its version.
    groups: HashMap<Arc<str>, (Arc<str>, u64)>,
    /// Assets that are new since the design was opened. The file has them
    /// even before anything uses them.
    fresh: BTreeSet<AssetId>,
    links: Arc<LibraryDocs>,
    /// When the first and the last change was made that the file doesn't
    /// have.
    waiting: Option<(i64, i64)>,
}

impl State {
    /// Opens a design from what its file holds and what its folder knows.
    pub fn open(folder: &Path, file: Document, hash: Arc<str>, now: i64) -> (Self, Vec<Notice>) {
        let head = Past::of(folder)
            .ok()
            .and_then(|past| past.head().map(|head| (past, head)));
        let Some((past, head)) = head else {
            return (Self::start(folder, file, hash, 0), Vec::new());
        };
        let start_again = |file: Document, hash: Arc<str>| {
            let state = Self::start(folder, file, hash, head.free);
            (state, vec![Notice::NewHistory])
        };
        if head.fit == Fit::Damaged {
            return start_again(file, hash);
        }
        // Only the last save counts, and one that was going on when Zoba
        // stopped. A file that is the same as an older save was put back on
        // purpose, for instance by git.
        let marks = &head.marks;
        let same = |mark: &Mark| mark.hash == hash;
        let is_mixed = marks.mixed.as_ref().is_some_and(same);
        let known = |mark: &Option<Mark>| mark.clone().filter(|mark| same(mark) && !is_mixed);
        let unfinished = known(&marks.saving);
        let whole = unfinished.clone().or_else(|| known(&marks.saved));
        let saved = whole.clone().or_else(|| marks.saved.clone());

        let ours = match &whole {
            Some(mark) if mark.revision == head.revision => Ok(file.clone()),
            Some(mark) => past
                .version(head.revision)
                .or_else(|_| past.replay(file.clone(), mark.revision, head.revision)),
            None => past.version(head.revision),
        };
        let on_disk = if let Some(mark) = &whole {
            Ok((Some(mark.revision), file.clone(), Arc::clone(&hash)))
        } else if is_mixed {
            Ok((None, file.clone(), Arc::clone(&hash)))
        } else if let Some(saved) = &saved {
            past.version(saved.revision)
                .map(|doc| (Some(saved.revision), doc, Arc::clone(&saved.hash)))
        } else {
            // It was never saved, so it is what the history starts from.
            let first = past.parts.first().map_or(0, |part| part.from);
            past.version(first).map(|doc| (Some(first), doc, "".into()))
        };
        let (Ok(ours), Ok((revision, doc, was))) = (ours, on_disk) else {
            return start_again(file, hash);
        };
        let writer = head.log.and_then(|(log, at)| Writer::resume(&log, at).ok());
        let since = saved.as_ref().map_or(0, |saved| saved.revision);
        let unsaved = head
            .notes
            .iter()
            .filter(|note| note.revision > since && note.by != Author::Outside)
            .count();
        let is_new = whole.is_none() && !is_mixed;
        let mut state = Self {
            now: Moment {
                revision: head.revision,
                doc: ours,
            },
            file: OnDisk {
                revision,
                doc,
                hash: was,
            },
            recorder: Recorder::new(folder, writer, head.marks),
            steps: AllSteps::of(&head.notes),
            notes: head.notes,
            oldest: head.from,
            recent: VecDeque::new(),
            seen: HashMap::new(),
            groups: HashMap::new(),
            fresh: BTreeSet::new(),
            links: Arc::default(),
            waiting: None,
        };
        if let Some(mark) = unfinished {
            // That save went through, and the next one is to start from it.
            state.recorder.saved(&state.now, mark, now);
        }
        let mut notices = Vec::new();
        if !state.is_saved() {
            state.waiting = Some((now, now));
        }
        if unsaved > 0 {
            notices.push(Notice::Recovered(unsaved));
        }
        if is_new {
            notices.extend(state.merge(file, hash, now));
        }
        (state, notices)
    }

    /// A design whose history starts now.
    fn start(folder: &Path, file: Document, hash: Arc<str>, revision: u64) -> Self {
        let saved = Mark {
            revision,
            hash: Arc::clone(&hash),
        };
        let marks = Marks {
            saved: Some(saved),
            ..Marks::default()
        };
        Self {
            now: Moment {
                revision,
                doc: file.clone(),
            },
            file: OnDisk {
                revision: Some(revision),
                doc: file,
                hash,
            },
            recorder: Recorder::new(folder, None, marks),
            notes: Vec::new(),
            oldest: revision,
            steps: AllSteps::default(),
            recent: VecDeque::new(),
            seen: HashMap::new(),
            groups: HashMap::new(),
            fresh: BTreeSet::new(),
            links: Arc::default(),
            waiting: None,
        }
    }

    /// The design now.
    pub const fn now(&self) -> &Moment {
        &self.now
    }

    /// Whether the file has everything.
    pub fn is_saved(&self) -> bool {
        self.file.revision == Some(self.now.revision)
    }

    /// When the first and the last change was made that the file doesn't
    /// have.
    pub const fn waiting(&self) -> Option<(i64, i64)> {
        self.waiting
    }

    /// Assets that nothing needs to use to stay in the file.
    pub const fn fresh(&self) -> &BTreeSet<AssetId> {
        &self.fresh
    }

    /// Tells the design which others are behind its libraries.
    pub fn link(&mut self, links: Arc<LibraryDocs>) {
        self.now.doc.link(Arc::clone(&links));
        self.links = links;
    }

    /// Makes an edit, unless it would undo something its author doesn't know
    /// about. The user sees every change as it happens, so theirs always
    /// goes through.
    pub fn commit(&mut self, by: &Author, edit: &Edit, now: i64) -> Result<Done, Stopped> {
        let doc = if edit.from.revision == self.now.revision {
            edit.doc.clone()
        } else {
            let change = Delta::between(&edit.from.doc, &edit.doc);
            let applied = change.apply(&self.now.doc, Removing::IfUntouched);
            if !applied.kept.is_empty() {
                return Err(Stopped::Stale);
            }
            applied.doc
        };
        if let Some(seen) = self.seen.get(by.key()).filter(|_| edit.part_of.is_none()) {
            let lost = Delta::between(&self.now.doc, &doc).overwrites(&seen.doc);
            if !lost.is_empty() {
                let since = seen.revision;
                let clashes = lost.into_iter().map(|what| Clash {
                    by: self.who_wrote(&what, since, by),
                    what,
                });
                return Err(Stopped::Refused(Box::new(Refused {
                    clashes: clashes.collect(),
                    news: self.look(by),
                })));
            }
        }
        if let Some(revision) = edit.part_of {
            return Ok(self.commit_part(by, edit, revision, doc, now));
        }
        let news = self.news(by);
        let turn = self.turn(by, edit.group.as_ref());
        let made = self.make(by, Arc::clone(&edit.what), turn, doc, now);
        if let (Some(group), Some(made)) = (&edit.group, &made) {
            let last = (Arc::clone(group), made.note.revision);
            self.groups.insert(by.key().into(), last);
        }
        self.knows(by);
        Ok(Done {
            now: self.now.clone(),
            made,
            news,
        })
    }

    /// Makes a change that belongs to an earlier one. Nobody is looking when
    /// it comes, so its author has still to be told what others did.
    fn commit_part(
        &mut self,
        by: &Author,
        edit: &Edit,
        revision: u64,
        doc: Document,
        now: i64,
    ) -> Done {
        let before = self.now.revision;
        let turn = Turn::With(revision);
        let made = self.make(by, Arc::clone(&edit.what), turn, doc, now);
        if let (Some(made), Some(seen)) = (&made, self.seen.get_mut(by.key()))
            && seen.revision < before
        {
            // But it knows its own part.
            seen.doc = made.delta.apply(&seen.doc, Removing::Always).doc;
        }
        Done {
            now: self.now.clone(),
            made,
            news: None,
        }
    }

    /// Whether a change is more of its author's last one.
    fn turn(&self, by: &Author, group: Option<&Arc<str>>) -> Turn {
        let last = self.steps.whose(by.key()).undo.last();
        let more =
            group
                .zip(self.groups.get(by.key()))
                .is_some_and(|(group, (before, revision))| {
                    group == before && last.and_then(|step| step.made.last()) == Some(revision)
                });
        if more { Turn::More } else { Turn::New }
    }

    /// Makes a change, and writes it down.
    fn make(
        &mut self,
        by: &Author,
        what: Arc<str>,
        turn: Turn,
        mut doc: Document,
        now: i64,
    ) -> Option<Made> {
        let delta = Delta::between(&self.now.doc, &doc);
        if delta.is_empty() {
            return None;
        }
        let note = Note {
            revision: self.now.revision + 1,
            at: now,
            by: by.clone(),
            what,
            turn,
        };
        self.recorder.change(&self.now.doc, &note, &delta);
        let new = delta
            .assets()
            .filter(|(_, change)| change.after.is_some())
            .map(|(id, _)| id.clone());
        self.fresh.extend(new);
        doc.link(Arc::clone(&self.links));
        self.now = Moment {
            revision: note.revision,
            doc,
        };
        let first = self.waiting.map_or(now, |(first, _)| first);
        self.waiting = Some((first, now));
        if let Some(seen) = self.seen.get_mut(by.key())
            && seen.revision + 1 == note.revision
        {
            // It knew everything before its own change, and so still does.
            *seen = self.now.clone();
        }
        self.steps.add(&note);
        self.notes.push(note.clone());
        let made = Made {
            note,
            delta: delta.into(),
        };
        if self.recent.len() == RECENT {
            self.recent.pop_front();
        }
        self.recent.push_back(made.clone());
        Some(made)
    }

    /// The changes made after a version, oldest first.
    pub fn since(&self, revision: u64) -> impl DoubleEndedIterator<Item = &Made> {
        self.recent
            .iter()
            .filter(move |made| made.note.revision > revision)
    }

    fn who_wrote(&self, what: &Wrote, since: u64, but: &Author) -> Option<Author> {
        // Whoever changed something inside a layer has a part in it.
        let mut inside: HashSet<Id> = HashSet::new();
        if let Wrote::Removed(id) = what {
            self.now.doc.walk_in(*id, &mut |layer, _| {
                inside.insert(layer.id);
                true
            });
        }
        self.since(since)
            .rev()
            .filter(|made| made.note.by != *but)
            .find(|made| {
                made.delta.wrote(what) || made.delta.layers().any(|(id, _)| inside.contains(&id))
            })
            .map(|made| made.note.by.clone())
    }

    /// What others changed since an agent last looked.
    fn news(&self, by: &Author) -> Option<News> {
        let seen = self.seen.get(by.key())?;
        let changes: Vec<Made> = self
            .since(seen.revision)
            .filter(|made| made.note.by != *by)
            .cloned()
            .collect();
        (!changes.is_empty()).then(|| News {
            seen: seen.clone(),
            now: self.now.clone(),
            changes,
        })
    }

    /// Notes that an author knows the design as it is now.
    fn knows(&mut self, by: &Author) {
        if !by.is_user() {
            self.seen.insert(by.key().into(), self.now.clone());
        }
    }

    /// What others changed since an agent last looked. From now on it knows.
    pub fn look(&mut self, by: &Author) -> Option<News> {
        let news = self.news(by);
        self.knows(by);
        news
    }

    /// Forgets what an agent knew, once it is gone.
    pub fn forget(&mut self, key: &str) {
        self.seen.remove(key);
        self.groups.remove(key);
    }

    /// Takes back an author's last step that still has an effect.
    pub fn undo(&mut self, by: &Author, now: i64) -> Option<Undone> {
        self.go(by, by, Way::Undo, now)
    }

    /// Makes a step again that was taken back.
    pub fn redo(&mut self, by: &Author, now: i64) -> Option<Undone> {
        self.go(by, by, Way::Redo, now)
    }

    /// Takes back another author's last step.
    pub fn take_back(&mut self, by: &Author, whose: &Author, now: i64) -> Option<Undone> {
        self.go(by, whose, Way::Undo, now)
    }

    /// What the next undo and the next redo of an author are about.
    pub fn next_steps(&self, by: &Author) -> [Option<Arc<str>>; 2] {
        let steps = self.steps.whose(by.key());
        [&steps.undo, &steps.redo].map(|steps| {
            let revision = *steps.last()?.made.first()?;
            Some(Arc::clone(&self.note(revision)?.what))
        })
    }

    fn note(&self, revision: u64) -> Option<&Note> {
        let at = self
            .notes
            .binary_search_by_key(&revision, |note| note.revision);
        at.ok().map(|at| &self.notes[at])
    }

    fn go(&mut self, by: &Author, whose: &Author, way: Way, now: i64) -> Option<Undone> {
        let key = whose.key();
        for _ in 0..=LOOK_BACK {
            let mut count = 0;
            loop {
                let steps = self.steps.whose(key);
                let steps = match way {
                    Way::Undo => &steps.undo,
                    Way::Redo => &steps.redo,
                };
                count += 1;
                let Some(step) = steps.len().checked_sub(count).map(|at| steps[at].clone()) else {
                    break;
                };
                let Some((doc, kept)) = self.without(&step, by) else {
                    break;
                };
                let turn = match way {
                    _ if by != whose => Turn::Back {
                        whose: key.into(),
                        steps: count,
                    },
                    Way::Undo => Turn::Undo(count),
                    Way::Redo => Turn::Redo(count),
                };
                let what = step.made.first().and_then(|first| self.note(*first));
                let what = what.map_or_else(|| "a change".into(), |note| Arc::clone(&note.what));
                // When it has no effect any more, the one before it is next.
                if let Some(made) = self.make(by, what, turn, doc, now) {
                    return Some(Undone {
                        now: self.now.clone(),
                        made,
                        kept,
                    });
                }
            }
            if way == Way::Redo || !self.look_back() {
                break;
            }
        }
        None
    }

    /// The design without a step, which stays where somebody has changed the
    /// same thing since.
    fn without(&self, step: &Step, by: &Author) -> Option<(Document, Vec<Kept>)> {
        let removing = if by.is_user() {
            Removing::Always
        } else {
            Removing::IfUntouched
        };
        let mut doc = self.now.doc.clone();
        let mut kept = Vec::new();
        for revision in step.made.iter().rev() {
            let recent = self
                .recent
                .iter()
                .find(|made| made.note.revision == *revision);
            let applied = if let Some(made) = recent {
                Delta::clone(&made.delta).reversed().apply(&doc, removing)
            } else {
                let past = Past::of(self.recorder.folder()).ok()?;
                let (before, after) = past.step(*revision).ok()?;
                let mut applied = Delta::between(&after, &before).apply(&doc, removing);
                applied.doc.borrow_assets(&before);
                applied
            };
            doc = applied.doc;
            kept.extend(applied.kept);
        }
        Some((doc, kept))
    }

    /// Reads one more part of the log, for steps from before. Says whether
    /// there was one.
    fn look_back(&mut self) -> bool {
        let Ok(past) = Past::of(self.recorder.folder()) else {
            return false;
        };
        let Some(part) = past.parts.iter().rev().find(|part| part.from < self.oldest) else {
            return false;
        };
        let mut notes = Past::notes(part);
        notes.retain(|note| note.revision <= self.oldest);
        self.oldest = part.from;
        notes.append(&mut self.notes);
        self.notes = notes;
        self.steps = AllSteps::of(&self.notes);
        true
    }

    /// Takes in a file that another program wrote. What it changed is changed
    /// here too, except where somebody has changed the same thing in Zoba.
    pub fn merge(&mut self, theirs: Document, hash: Arc<str>, now: i64) -> Option<Notice> {
        let what: Arc<str> = "Changed by another program".into();
        let change = Delta::between(&self.file.doc, &theirs);
        let applied = change.apply(&self.now.doc, Removing::IfUntouched);
        let mut notice = None;
        // A crash halfway would leave their version without what was changed
        // here, so all of it is written down in one go.
        self.recorder.hold();
        if applied.kept.is_empty() {
            self.make(&Author::Outside, what, Turn::New, applied.doc, now);
        } else {
            // The history gets their version whole, and then what became of
            // it.
            self.make(&Author::Outside, what, Turn::New, theirs.clone(), now);
            self.given(theirs.clone(), Arc::clone(&hash), self.now.revision, now);
            let what = "Kept what was changed here".into();
            self.make(&Author::Zoba, what, Turn::New, applied.doc, now);
            notice = Some(Notice::Merged(applied.kept));
        }
        if self.now.doc == theirs {
            self.given(theirs, hash, self.now.revision, now);
        } else if notice.is_none() {
            let mark = Mark {
                revision: self.now.revision,
                hash: Arc::clone(&hash),
            };
            self.recorder.mixed(&self.now, mark, now);
            self.file = OnDisk {
                revision: None,
                doc: theirs,
                hash,
            };
            self.waiting = self.waiting.or(Some((now, now)));
        }
        self.recorder.release();
        notice
    }

    /// Notes that the file has a version.
    pub fn given(&mut self, doc: Document, hash: Arc<str>, revision: u64, now: i64) {
        let mark = Mark {
            revision,
            hash: Arc::clone(&hash),
        };
        self.recorder.saved(&self.now, mark, now);
        self.file = OnDisk {
            revision: Some(revision),
            doc,
            hash,
        };
        self.waiting = if self.is_saved() {
            None
        } else {
            self.waiting.map(|(_, last)| (last, last))
        };
    }

    /// Notes that the file is about to be given a version.
    pub fn saving(&mut self, mark: Mark, now: i64) {
        self.recorder.saving(&self.now, mark, now);
    }

    /// Tries to write the log again, after something went wrong.
    pub fn mend(&mut self, now: i64) {
        self.recorder.mend(&self.now, now);
    }

    /// The changes that are in memory, oldest first, and the version they
    /// start after.
    pub fn notes(&self) -> (u64, &[Note]) {
        (self.oldest, &self.notes)
    }
}

#[cfg(test)]
#[path = "state_tests.rs"]
mod tests;
