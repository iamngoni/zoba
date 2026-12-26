//
//  Zoba
//  earlier.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What a design was earlier: who did what, any version of it, and the ways
//! back.

use std::{collections::HashMap, io, ops::RangeInclusive, path::PathBuf, sync::Arc};

use zoba_doc::{Delta, Document, Kept, Removing};
use zoba_file::Id;

use crate::{
    Author, Design, Done, Lost, Made, Moment, Named, NotMade, Note, design::lock, log::took_back,
    named, past::Past,
};

/// A version in a design's history.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Version {
    /// Its number.
    pub revision: u64,
    /// When it was made, in milliseconds since 1970.
    pub at: i64,
    /// The change that made it. Of old days only one version is kept,
    /// without what led to it.
    pub note: Option<Note>,
    /// Its name, if it was given one.
    pub name: Option<Arc<str>>,
}

/// A change from the history that was taken back.
#[derive(Clone, Debug)]
pub struct Reverted {
    /// The change that did it. `None` when it had no effect any more.
    pub made: Option<Made>,
    /// What stayed as it is, because somebody changed it since.
    pub kept: Vec<Kept>,
}

impl Design {
    /// Where its history is.
    pub(crate) fn room(&self) -> PathBuf {
        lock(&self.0.state).recorder.folder().to_owned()
    }

    /// The versions before this one, or the latest, newest first.
    #[must_use]
    pub fn history(&self, before: Option<u64>, most: usize) -> Vec<Version> {
        let before = before.unwrap_or(u64::MAX);
        let room = self.room();
        let names: HashMap<u64, Arc<str>> = named::all(&room)
            .into_iter()
            .map(|named| (named.revision, named.name))
            .collect();
        let version = |revision: u64, at: i64, note: Option<Note>| Version {
            revision,
            at,
            name: names.get(&revision).cloned(),
            note,
        };
        let of = |note: &Note| version(note.revision, note.at, Some(note.clone()));
        let newest_first = |notes: &[Note]| -> Vec<Version> {
            let notes = notes.iter().rev().filter(|note| note.revision < before);
            notes.map(of).collect()
        };
        let (oldest, mut all) = {
            let state = lock(&self.0.state);
            let (oldest, notes) = state.notes();
            (oldest, newest_first(notes))
        };
        let parts = Past::of(&room).map_or_default(|past| past.parts);
        for (at, part) in parts.iter().enumerate().rev() {
            if all.len() >= most {
                break;
            }
            if part.from < oldest {
                all.extend(newest_first(&Past::notes(part)));
            }
            // Nothing says what led to the first version there is, or to one
            // that is all that is left of its day.
            let led = at.checked_sub(1).is_some_and(|at| parts[at].log.is_some());
            if !led && part.base.is_some() && part.from < before {
                all.push(version(part.from, part.at, None));
            }
        }
        all.truncate(most);
        all
    }

    /// The latest changes of some layers, newest first. It may have to read
    /// some of the history for this, which takes a moment.
    #[must_use]
    pub fn changes_of(&self, layers: &[Id], most: usize) -> Vec<Note> {
        /// How much of the history is read. A part is a day, or 4 MB of one.
        const PARTS: usize = 4;
        let (mut all, oldest) = {
            let state = lock(&self.0.state);
            let concerns = |made: &&Made| made.delta.layers().any(|(id, _)| layers.contains(&id));
            let own = state.since(0).rev().filter(concerns).take(most);
            let own: Vec<Note> = own.map(|made| made.note.clone()).collect();
            let first = state.since(0).next().map(|made| made.note.revision);
            (own, first.unwrap_or(state.now().revision + 1))
        };
        let parts = if all.len() < most {
            Past::of(&self.room()).map_or_default(|past| past.parts)
        } else {
            Vec::new()
        };
        let older = parts.iter().rev().filter(|part| part.from < oldest);
        for part in older.take(PARTS) {
            let own = Past::notes_about(part, layers).into_iter().rev();
            all.extend(own.filter(|note| note.revision < oldest));
            if all.len() >= most {
                break;
            }
        }
        all.truncate(most);
        all
    }

    /// The design as it was at a version.
    ///
    /// # Errors
    ///
    /// Says when the history doesn't have it.
    pub fn version(&self, revision: u64) -> Result<Document, Lost> {
        let now = self.now();
        if now.revision == revision {
            return Ok(now.doc);
        }
        let past = Past::of(&self.room()).map_err(|_| Lost::Gone(revision))?;
        past.version(revision)
    }

    /// The design as it was at two versions, the earlier one first. This is
    /// quicker than asking for one after the other.
    ///
    /// # Errors
    ///
    /// Says when the history doesn't have them.
    pub fn versions(&self, from: u64, to: u64) -> Result<(Document, Document), Lost> {
        let past = Past::of(&self.room()).map_err(|_| Lost::Gone(from))?;
        let before = past.version(from)?;
        let after = past.replay(before.clone(), from, to)?;
        Ok((before, after))
    }

    /// Makes the design as it was at a version. That is a change of its own,
    /// which can be taken back like any other.
    ///
    /// # Errors
    ///
    /// Says when the history doesn't have it, or what it would undo of what
    /// others did.
    pub fn restore(&self, by: &Author, revision: u64) -> Result<Done, NotMade<Lost>> {
        let old = self.version(revision).map_err(NotMade::Failed)?;
        let mut named = self.named_versions().into_iter();
        let name = named.find(|own| own.revision == revision);
        let what = name.map_or_else(
            || format!("Went back to version {revision}"),
            |own| format!("Went back to “{}”", own.name),
        );
        self.edit(by, &what, |now| {
            let mut old = old.clone();
            old.link(now.doc.linked().clone().into());
            Ok(old)
        })
    }

    /// Takes back what was done from one version to another, wherever that is
    /// in the history. What was done since stays, and so does whatever of it
    /// somebody has changed since. That is a change of its own, and `None`
    /// when it wouldn't change anything.
    ///
    /// # Errors
    ///
    /// Says when the history doesn't have it, or what it would undo of what
    /// others did.
    pub fn revert(
        &self,
        by: &Author,
        steps: RangeInclusive<u64>,
    ) -> Result<Reverted, NotMade<Lost>> {
        let (first, last) = steps.into_inner();
        let note = self.history(last.checked_add(1), 1).pop();
        let note = note.filter(|own| own.revision == last);
        let gone = || NotMade::Failed(Lost::Gone(last));
        let note = note.and_then(|own| own.note).ok_or_else(gone)?;
        let from = first.checked_sub(1).ok_or_else(gone)?;
        let (before, after) = self.versions(from, last).map_err(NotMade::Failed)?;
        let back = Delta::between(&after, &before);
        let mut kept = Vec::new();
        let done = self.edit(by, &took_back(&note.says()), |now| {
            let mut applied = back.apply(&now.doc, Removing::IfUntouched);
            applied.doc.borrow_assets(&before);
            kept = applied.kept;
            Ok(applied.doc)
        })?;
        Ok(Reverted {
            made: done.made,
            kept,
        })
    }

    /// Gives the version now a name, which keeps it for good.
    ///
    /// # Errors
    ///
    /// Says why it can't be written.
    pub fn name_version(&self, by: &Author, name: &str) -> io::Result<Named> {
        self.keep(by, &self.now(), name)
    }

    /// The same for any version there is.
    ///
    /// # Errors
    ///
    /// Says why it can't be written, or that it isn't there.
    pub fn name_version_at(&self, by: &Author, revision: u64, name: &str) -> io::Result<Named> {
        let doc = self.version(revision).map_err(io::Error::other)?;
        self.keep(by, &Moment { revision, doc }, name)
    }

    fn keep(&self, by: &Author, moment: &Moment, name: &str) -> io::Result<Named> {
        let named = Named {
            revision: moment.revision,
            at: self.0.clock.now(),
            name: name.into(),
            by: by.clone(),
        };
        named::add(&self.room(), &moment.doc, named.clone())?;
        Ok(named)
    }

    /// Takes a version's name away. Says whether it had one.
    ///
    /// # Errors
    ///
    /// Says why it can't be written.
    pub fn forget_name(&self, revision: u64) -> io::Result<bool> {
        named::remove(&self.room(), revision)
    }

    /// The versions that have names, oldest first.
    #[must_use]
    pub fn named_versions(&self) -> Vec<Named> {
        named::all(&self.room())
    }
}

#[cfg(test)]
#[path = "earlier_tests.rs"]
mod tests;
