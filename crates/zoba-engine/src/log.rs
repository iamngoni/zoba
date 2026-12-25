//
//  Zoba
//  log.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! A design's log: every change, written down before it is confirmed.
//!
//! One log does three jobs. After a crash, it has what the file doesn't have
//! yet. Every old version can be made from it. And it remembers what each
//! author did, so undo still works tomorrow.
//!
//! It is kept in parts, one or more for each day. A part has a line for each
//! change, and starts from a whole version of the design that is kept beside
//! it.

use std::{
    ffi::OsString,
    fs::{File, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
    sync::Arc,
};

use serde::{Deserialize, Serialize};
use serde_json::value::RawValue;
use zoba_file::JsonMap;

use crate::{Author, who::day};

/// How big a part gets before the next one starts.
const FULL: u64 = 4 << 20;

/// The version of the way lines are written.
const VERSION: u64 = 1;

/// A change, without what it changed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Note {
    /// The version it made. The first change makes version 1.
    #[serde(rename = "r")]
    pub revision: u64,
    /// When, in milliseconds since 1970.
    pub at: i64,
    /// Who made it.
    pub by: Author,
    /// What it did, in a few words.
    pub what: Arc<str>,
    /// How it goes with what its author did before.
    #[serde(skip_serializing_if = "Turn::is_new")]
    pub turn: Turn,
}

/// What a change says that takes back another one.
const TOOK: &str = "Took back";
/// And one that makes it again.
const BROUGHT: &str = "Brought back";

/// What it is that was taken back, or brought back.
fn within<'a>(says: &'a str, verb: &str) -> Option<&'a str> {
    let rest = says.strip_prefix(verb)?.strip_prefix(" “")?;
    rest.strip_suffix('”')
}

/// What to say of taking back a change that says this.
pub(crate) fn took_back(says: &str) -> String {
    if let Some(what) = within(says, TOOK) {
        return format!("{BROUGHT} “{what}”");
    }
    let what = within(says, BROUGHT).unwrap_or(says);
    format!("{TOOK} “{what}”")
}

impl Note {
    /// What it did. Of a change that takes another one back, or makes it
    /// again, [`Self::what`] is only what that one did.
    #[must_use]
    pub fn says(&self) -> Arc<str> {
        match &self.turn {
            Turn::Undo(_) | Turn::Back { .. } => took_back(&self.what).into(),
            Turn::Redo(_) if within(&self.what, TOOK).is_none() => {
                format!("{BROUGHT} “{}”", self.what).into()
            }
            Turn::New | Turn::More | Turn::With(_) | Turn::Redo(_) => Arc::clone(&self.what),
        }
    }
}

/// How a change goes with its author's earlier ones.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Turn {
    /// It is a step of its own.
    #[default]
    New,
    /// It is more of the step before, such as the next letter of a word.
    More,
    /// It belongs to the step that has this version, however long ago that
    /// was, such as a picture that took a while to make.
    With(u64),
    /// It takes back this many steps of its author.
    Undo(usize),
    /// It makes this many steps again.
    Redo(usize),
    /// It takes back steps of another author.
    Back {
        /// The other author's [key](Author::key).
        whose: Arc<str>,
        /// How many.
        steps: usize,
    },
}

impl Turn {
    const fn is_new(&self) -> bool {
        matches!(self, Self::New)
    }
}

/// A version that the file was given.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Mark {
    #[serde(rename = "r")]
    pub revision: u64,
    /// A name made from what the file holds.
    pub hash: Arc<str>,
}

/// What is known of the design's file. After a crash this tells what Zoba
/// wrote to it from what another program did.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Marks {
    /// What it was given last.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub saved: Option<Mark>,
    /// What it was about to be given after that. When Zoba stops then, the
    /// file has the one or the other.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub saving: Option<Mark>,
    /// What another program wrote to it after that.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mixed: Option<Mark>,
}

impl Marks {
    pub fn saving(&mut self, mark: Mark) {
        self.saving = Some(mark);
    }

    pub fn saved(&mut self, mark: Mark) {
        *self = Self {
            saved: Some(mark),
            ..Self::default()
        };
    }

    pub fn mixed(&mut self, mark: Mark) {
        self.mixed = Some(mark);
        self.saving = None;
    }
}

/// A line to write.
#[derive(Serialize)]
#[serde(untagged)]
pub(crate) enum Entry<'a> {
    /// What a part starts from, and what was known of the file then.
    Start {
        log: u64,
        from: u64,
        #[serde(flatten)]
        marks: &'a Marks,
    },
    Change {
        #[serde(flatten)]
        note: &'a Note,
        change: &'a JsonMap,
    },
    /// The file is about to be given a version. A crash right after this
    /// leaves the old one or the new one.
    Saving { saving: &'a Mark },
    /// The file has it.
    Saved { saved: &'a Mark },
    /// Another program wrote this to the file. It is all in this version, but
    /// the file doesn't have all of this version.
    Mixed { mixed: &'a Mark },
}

/// A line that was read.
#[derive(Debug)]
pub(crate) enum Line<'a> {
    /// What was known of the file when the part was started.
    Start(Marks),
    /// A change, and the text of what it changed.
    Change(Note, &'a str),
    Saving(Mark),
    Saved(Mark),
    Mixed(Mark),
}

/// Every key any line has.
#[derive(Deserialize)]
struct Keys<'a> {
    log: Option<u64>,
    r: Option<u64>,
    at: Option<i64>,
    by: Option<Author>,
    what: Option<Arc<str>>,
    #[serde(default)]
    turn: Turn,
    #[serde(borrow)]
    change: Option<&'a RawValue>,
    saved: Option<Mark>,
    saving: Option<Mark>,
    mixed: Option<Mark>,
}

/// What a line looks like in the log.
pub(crate) fn line(entry: &Entry<'_>) -> io::Result<Vec<u8>> {
    let mut line = serde_json::to_vec(entry)?;
    line.push(b'\n');
    Ok(line)
}

/// Reads one line, unless it is damaged.
pub(crate) fn read(line: &str) -> Option<Line<'_>> {
    let keys: Keys<'_> = serde_json::from_str(line).ok()?;
    if let Some(version) = keys.log {
        let marks = Marks {
            saved: keys.saved,
            saving: keys.saving,
            mixed: keys.mixed,
        };
        return (version == VERSION).then_some(Line::Start(marks));
    }
    if let Some(change) = keys.change {
        let note = Note {
            revision: keys.r?,
            at: keys.at?,
            by: keys.by?,
            what: keys.what?,
            turn: keys.turn,
        };
        return Some(Line::Change(note, change.get()));
    }
    let saving = keys.saving.map(Line::Saving);
    let saved = keys.saved.map(Line::Saved);
    saving.or(saved).or(keys.mixed.map(Line::Mixed))
}

/// How much of a part could be read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Fit {
    /// All of it.
    Whole,
    /// All but the end, which was being written when Zoba stopped.
    Torn,
    /// Something in the middle is damaged, and what follows was left out.
    Damaged,
}

/// Reads the lines of a part, up to the first that can't be.
pub(crate) struct Lines<'a> {
    rest: &'a str,
    pub fit: Fit,
}

impl<'a> Lines<'a> {
    pub const fn of(text: &'a str) -> Self {
        Self {
            rest: text,
            fit: Fit::Whole,
        }
    }
}

impl<'a> Iterator for Lines<'a> {
    type Item = Line<'a>;

    fn next(&mut self) -> Option<Line<'a>> {
        if self.rest.is_empty() {
            return None;
        }
        let (line, rest) = self.rest.split_once('\n').unwrap_or_else(|| {
            // Even when it can be read, nothing may be written behind it.
            self.fit = Fit::Torn;
            (self.rest, "")
        });
        self.rest = rest;
        let found = read(line);
        if found.is_none() {
            self.fit = if rest.trim().is_empty() {
                Fit::Torn
            } else {
                Fit::Damaged
            };
            self.rest = "";
        }
        found
    }
}

/// What a file in a design's folder is called: the version it starts from,
/// when it was made, and what it is.
pub(crate) fn part_path(folder: &Path, from: u64, at: i64, ending: &str) -> PathBuf {
    folder.join(format!("{from:08}-{at}.{ending}"))
}

/// The part being written.
#[derive(Debug)]
pub(crate) struct Writer {
    file: File,
    /// What the file is called.
    name: OsString,
    at: i64,
    size: u64,
    /// Whether some of it may not be on the disk yet.
    unsettled: bool,
}

impl Writer {
    /// Starts a part. It is told what is known of the file.
    pub fn start(path: &Path, from: u64, at: i64, marks: &Marks) -> io::Result<Self> {
        let file = OpenOptions::new()
            .append(true)
            .create_new(true)
            .open(path)?;
        let mut writer = Self {
            file,
            name: path.file_name().unwrap_or_default().to_owned(),
            at,
            size: 0,
            unsettled: false,
        };
        let log = VERSION;
        writer.put(&line(&Entry::Start { log, from, marks })?)?;
        Ok(writer)
    }

    /// Goes on with a part that was started earlier.
    pub fn resume(path: &Path, at: i64) -> io::Result<Self> {
        let file = OpenOptions::new().append(true).open(path)?;
        let size = file.metadata()?.len();
        Ok(Self {
            file,
            name: path.file_name().unwrap_or_default().to_owned(),
            at,
            size,
            unsettled: false,
        })
    }

    /// Lets go of the file, whose name and time are what it takes to go on.
    pub fn pause(self) -> (OsString, i64) {
        // A disk that can't promise this doesn't lose anything yet.
        let _ = self.file.sync_all();
        (self.name, self.at)
    }

    /// Whether the next change should start another part. After the clock was
    /// set back, this one goes on until it is later again.
    pub fn is_full(&self, now: i64) -> bool {
        self.size >= FULL || day(now) > day(self.at)
    }

    /// Writes lines in one go. When this returns, they survive Zoba being
    /// stopped, though not yet a power cut. When Zoba is stopped before, none
    /// of them is there.
    pub fn put(&mut self, lines: &[u8]) -> io::Result<()> {
        self.file.write_all(lines)?;
        self.size += lines.len() as u64;
        self.unsettled = true;
        Ok(())
    }

    /// The file, when something in it still has to be brought to the disk.
    /// Settling takes a while, so it is done without holding up the next
    /// line.
    pub fn unsettled(&mut self) -> Option<File> {
        if !self.unsettled {
            return None;
        }
        let file = self.file.try_clone().ok()?;
        self.unsettled = false;
        Some(file)
    }
}

#[cfg(test)]
#[path = "log_tests.rs"]
mod tests;
