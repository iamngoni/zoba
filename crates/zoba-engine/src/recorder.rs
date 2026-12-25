//
//  Zoba
//  recorder.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Writes a design's changes down as they are made.
//!
//! Work never stops because the log can't be written, for instance when the
//! disk is full. The design says what is wrong, and as soon as writing works
//! again, a new part starts from a whole version.

use std::{
    fs::{self, File},
    io,
    path::{Path, PathBuf},
};

use zoba_doc::{Delta, Document};
use zoba_file::Id;

use crate::{
    Moment, Note,
    log::{Entry, Mark, Marks, Writer, line, part_path},
    past::last_start,
    rooms,
    shelf::Shelf,
};

/// A whole version that a part starts from, still to be written.
#[derive(Debug)]
pub(crate) struct Base {
    path: PathBuf,
    shelf: Shelf,
    doc: Document,
}

impl Base {
    /// Writes it. This takes a while for a big design, so it is done without
    /// holding up changes.
    pub fn write(&self) -> io::Result<()> {
        self.shelf.write_version(&self.path, &self.doc).map(drop)
    }
}

#[derive(Debug)]
pub(crate) struct Recorder {
    folder: PathBuf,
    shelf: Shelf,
    /// `None` until the first change, and after a line couldn't be written.
    writer: Option<Writer>,
    /// The lines so far, while some are gathered to be written in one go.
    held: Option<Vec<u8>>,
    bases: Vec<Base>,
    marks: Marks,
    /// Why a line couldn't be written.
    trouble: Option<String>,
    /// Why a whole version couldn't be written.
    unwritten: Option<String>,
}

impl Recorder {
    /// Goes on in a design's folder. `writer` is its last part, when that can
    /// be written further.
    pub fn new(folder: &Path, writer: Option<Writer>, marks: Marks) -> Self {
        Self {
            folder: folder.to_owned(),
            shelf: Shelf::in_folder(folder),
            writer,
            held: None,
            bases: Vec::new(),
            marks,
            trouble: None,
            unwritten: None,
        }
    }

    /// The design's folder.
    pub fn folder(&self) -> &Path {
        &self.folder
    }

    /// What keeps it from writing, if anything.
    pub fn trouble(&self) -> Option<&str> {
        self.trouble.as_deref().or(self.unwritten.as_deref())
    }

    /// Writes a change down. `before` is the design as it was.
    pub fn change(&mut self, before: &Document, note: &Note, delta: &Delta) {
        let change = &delta.record(|asset| self.shelf.keep(asset));
        let is_full = self
            .writer
            .as_ref()
            .is_none_or(|log| self.held.is_none() && log.is_full(note.at));
        let started = if is_full {
            self.start(before, note.revision.saturating_sub(1), note.at)
        } else {
            Ok(())
        };
        self.put(started, &Entry::Change { note, change });
    }

    /// Says that the file is about to be given a version. The design may have
    /// moved on since: it is `now`.
    pub fn saving(&mut self, now: &Moment, mark: Mark, at: i64) {
        self.mark(now, at, &Entry::Saving { saving: &mark });
        self.marks.saving(mark);
    }

    /// Says that the file has it.
    pub fn saved(&mut self, now: &Moment, mark: Mark, at: i64) {
        self.mark(now, at, &Entry::Saved { saved: &mark });
        self.marks.saved(mark);
    }

    /// Says that another program wrote to the file, and that all of it is in
    /// the design now.
    pub fn mixed(&mut self, now: &Moment, mark: Mark, at: i64) {
        self.mark(now, at, &Entry::Mixed { mixed: &mark });
        self.marks.mixed(mark);
    }

    /// Starts again after something went wrong, from the design as it is.
    pub fn mend(&mut self, now: &Moment, at: i64) {
        if self.trouble.is_some() && self.writer.is_none() {
            let started = self.start(&now.doc, now.revision, at);
            self.went(started);
        }
    }

    /// Gathers what follows, until it is [released](Self::release). A crash
    /// leaves all of it or nothing.
    pub fn hold(&mut self) {
        self.held = Some(Vec::new());
    }

    /// Writes what was gathered.
    pub fn release(&mut self) {
        let lines = self.held.take().unwrap_or_default();
        if let Some(log) = self.writer.as_mut().filter(|_| !lines.is_empty()) {
            let written = log.put(&lines);
            self.went(written);
        }
    }

    fn mark(&mut self, now: &Moment, at: i64, entry: &Entry<'_>) {
        // Only a change starts another part while there is one, because a
        // part goes on from the version it starts with.
        let started = if self.writer.is_none() {
            self.start(&now.doc, now.revision, at)
        } else {
            Ok(())
        };
        self.put(started, entry);
    }

    fn put(&mut self, started: io::Result<()>, entry: &Entry<'_>) {
        let line = started.and_then(|()| line(entry));
        let written = line.and_then(|line| match (&mut self.held, &mut self.writer) {
            (Some(held), _) => {
                held.extend(line);
                Ok(())
            }
            (None, Some(log)) => log.put(&line),
            (None, None) => Ok(()),
        });
        self.went(written);
    }

    fn went(&mut self, written: io::Result<()>) {
        self.trouble = written.err().map(|error| {
            // What is behind half a line can't be read.
            self.writer = None;
            error.to_string()
        });
    }

    fn start(&mut self, doc: &Document, from: u64, now: i64) -> io::Result<()> {
        fs::create_dir_all(&self.folder)?;
        // Parts are put in order by when they were started. So each is later
        // than the one before it, even when the clock was set back since.
        let at = last_start(&self.folder)?.map_or(now, |last| now.max(last + 1));
        let base = Base {
            path: part_path(&self.folder, from, at, "zob.gz"),
            shelf: self.shelf.clone(),
            doc: doc.clone(),
        };
        // When no part leads here, nothing that follows can be made again
        // without the whole version. So it can't wait, and is there before
        // the log is: Zoba may be stopped between the two.
        let can_wait = self.writer.is_some();
        if !can_wait {
            base.write()?;
        }
        let path = part_path(&self.folder, from, at, "jsonl");
        let log = Writer::start(&path, from, at, &self.marks).inspect_err(|_| {
            let _ = fs::remove_file(&path);
            let _ = fs::remove_file(&base.path);
        })?;
        self.writer = Some(log);
        if can_wait {
            self.bases.push(base);
        }
        Ok(())
    }

    /// The whole versions that still have to be written.
    pub fn bases(&mut self) -> Vec<Base> {
        self.unwritten = None;
        std::mem::take(&mut self.bases)
    }

    /// Takes one back that couldn't be written now.
    pub fn keep_base(&mut self, base: Base, why: &io::Error) {
        self.unwritten = Some(why.to_string());
        self.bases.push(base);
    }

    /// The part being written, when it has lines that aren't on the disk yet.
    pub fn unsettled(&mut self) -> Option<File> {
        self.writer.as_mut().and_then(Writer::unsettled)
    }

    /// Gives its folder the name that goes with where the design's file is
    /// now. When that can't be, it goes on in the one it has, and the next
    /// time the design is opened, that is found by its ID.
    pub fn follow(&mut self, id: Id, path: &Path) {
        // Windows doesn't rename a folder while something in it is open.
        let part = self.writer.take_if(|_| cfg!(windows)).map(Writer::pause);
        if let Ok(folder) = rooms::rename(&self.folder, id, path) {
            self.moved(&folder);
        }
        if let Some((name, at)) = part {
            // Without it, the next line starts another.
            self.writer = Writer::resume(&self.folder.join(name), at).ok();
        }
    }

    /// Goes on in another folder, after the one it was in was given another
    /// name.
    fn moved(&mut self, folder: &Path) {
        for base in &mut self.bases {
            if let Some(name) = base.path.file_name() {
                base.path = folder.join(name);
            }
            base.shelf = Shelf::in_folder(folder);
        }
        folder.clone_into(&mut self.folder);
        self.shelf = Shelf::in_folder(folder);
    }
}

#[cfg(test)]
#[path = "recorder_tests.rs"]
mod tests;
