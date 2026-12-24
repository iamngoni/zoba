//
//  Zoba
//  past.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What a design was: any version, made again from its log.

use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::{self, BufRead, BufReader, Read},
    path::{Path, PathBuf},
};

use flate2::read::GzDecoder;
use thiserror::Error;
use zoba_doc::Document;
use zoba_file::{Id, JsonMap};

use crate::{
    Note,
    log::{Fit, Line, Lines, Marks, read},
    shelf::{Shelf, text, unpack},
};

/// Why an old version can't be had.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum Lost {
    /// It was never there, or was thrown away for being old.
    #[error("there is no version {0} in this design's history")]
    Gone(u64),
    /// The history has a gap or can't be read.
    #[error("version {0} can't be made again, because the history is damaged: {1}")]
    Damaged(u64, String),
}

/// A stretch of the log, and the version it starts from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Part {
    /// The version it starts from.
    pub from: u64,
    /// When it was started.
    pub at: i64,
    pub log: Option<PathBuf>,
    pub base: Option<PathBuf>,
}

/// What the file of a version that was given a name ends in.
pub(crate) const NAMED: &str = "named.zob.gz";

/// What a part's file is, by its name.
fn part_name(name: &str) -> Option<(u64, i64, &str)> {
    let (from, rest) = name.split_once('-')?;
    let (at, ending) = rest.split_once('.')?;
    Some((from.parse().ok()?, at.parse().ok()?, ending))
}

/// When the latest part in a design's folder was started, by its name.
pub(crate) fn last_start(folder: &Path) -> io::Result<Option<i64>> {
    let mut last = None;
    for entry in fs::read_dir(folder)? {
        let name = entry?.file_name();
        let part = name.to_str().and_then(part_name);
        last = last.max(part.map(|(_, at, _)| at));
    }
    Ok(last)
}

/// Where the last part ends.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Head {
    /// The last version.
    pub revision: u64,
    /// The version that the last part starts from.
    pub from: u64,
    /// The changes of the last part.
    pub notes: Vec<Note>,
    /// What is known of the file.
    pub marks: Marks,
    /// The last part's log and when it was started, if more can be written
    /// behind it.
    pub log: Option<(PathBuf, i64)>,
    pub fit: Fit,
    /// A version that no change has yet, even if some can't be read.
    pub free: u64,
}

/// What a log says.
struct Told {
    notes: Vec<Note>,
    marks: Marks,
    fit: Fit,
}

impl Told {
    fn by(text: &str) -> Self {
        let mut told = Self {
            notes: Vec::new(),
            marks: Marks::default(),
            fit: Fit::Whole,
        };
        let mut lines = Lines::of(text);
        for line in lines.by_ref() {
            match line {
                Line::Start(marks) => told.marks = marks,
                Line::Change(note, _) => told.notes.push(note),
                Line::Saving(mark) => told.marks.saving(mark),
                Line::Saved(mark) => told.marks.saved(mark),
                Line::Mixed(mark) => told.marks.mixed(mark),
            }
        }
        told.fit = lines.fit;
        told
    }
}

/// Everything a design's folder holds.
#[derive(Clone, Debug)]
pub(crate) struct Past {
    pub shelf: Shelf,
    /// Oldest first.
    pub parts: Vec<Part>,
    /// Whole versions that were given a name.
    pub named: BTreeMap<u64, PathBuf>,
}

impl Past {
    /// Looks through a design's folder.
    pub fn of(folder: &Path) -> io::Result<Self> {
        let mut parts: BTreeMap<(u64, i64), Part> = BTreeMap::new();
        let mut named = BTreeMap::new();
        for entry in fs::read_dir(folder)? {
            let path = entry?.path();
            let name = path.file_name().and_then(|name| name.to_str());
            let Some((from, at, ending)) = name.and_then(part_name) else {
                continue;
            };
            let part = parts.entry((from, at)).or_insert(Part {
                from,
                at,
                log: None,
                base: None,
            });
            match ending {
                // One that is also there packed was being packed when Zoba
                // stopped.
                "jsonl" => part.log = Some(path),
                "jsonl.gz" if part.log.is_none() => part.log = Some(path),
                "zob.gz" => part.base = Some(path),
                NAMED => {
                    named.insert(from, path);
                }
                _ => {}
            }
        }
        let mut parts: Vec<Part> = parts.into_values().collect();
        // Zoba may have stopped while it started a log. Nothing is in it then.
        for part in parts.iter_mut().rev() {
            match &part.log {
                Some(log) if has_started(log) => break,
                _ => part.log = None,
            }
        }
        parts.retain(|part| part.log.is_some() || part.base.is_some());
        Ok(Self {
            shelf: Shelf::in_folder(folder),
            parts,
            named,
        })
    }

    /// Where the log ends. `None` when nothing was ever changed.
    pub fn head(&self) -> Option<Head> {
        let last = self.parts.last()?;
        let mut head = Head {
            revision: last.from,
            from: last.from,
            notes: Vec::new(),
            marks: Marks::default(),
            log: None,
            fit: Fit::Whole,
            free: last.from + 1,
        };
        let mut logs = self
            .parts
            .iter()
            .rev()
            .filter_map(|part| part.log.as_deref());
        let Some(log) = logs.next() else {
            return Some(head);
        };
        let Ok(text) = text_of(log) else {
            head.fit = Fit::Damaged;
            return Some(head);
        };
        let told = Told::by(&text);
        head.marks = told.marks;
        if last.log.is_none() {
            // Only the whole version is there. What is known of the file is
            // in the part before it.
            return Some(head);
        }
        head.revision = told.notes.last().map_or(last.from, |note| note.revision);
        head.notes = told.notes;
        head.fit = told.fit;
        head.free = head.revision + 1;
        if head.fit == Fit::Damaged {
            let later = text.lines().filter_map(read).filter_map(|line| match line {
                Line::Change(note, _) => Some(note.revision + 1),
                _ => None,
            });
            // One more for the line that can't be read.
            head.free = later.max().unwrap_or(0).max(head.free) + 1;
        }
        // Without its whole version it can still be read, thanks to the parts
        // before it. The next change starts one that has everything.
        let goes_on = head.fit == Fit::Whole && last.base.is_some() && !is_packed(log);
        head.log = goes_on.then(|| (log.to_owned(), last.at));
        Some(head)
    }

    /// The changes in a part, oldest first.
    pub fn notes(part: &Part) -> Vec<Note> {
        let Some(text) = part.log.as_deref().and_then(|log| text_of(log).ok()) else {
            return Vec::new();
        };
        Lines::of(&text)
            .filter_map(|line| match line {
                Line::Change(note, _) => Some(note),
                _ => None,
            })
            .collect()
    }

    /// The changes in a part that some layers have a part in, oldest first.
    pub fn notes_about(part: &Part, layers: &[Id]) -> Vec<Note> {
        let Some(text) = part.log.as_deref().and_then(|log| text_of(log).ok()) else {
            return Vec::new();
        };
        // This is how the lines of the layers start that a change wrote.
        let wanted = layers.iter().map(|id| format!("\"layer\":\"{id}\""));
        let wanted: Vec<String> = wanted.collect();
        Lines::of(&text)
            .filter_map(|line| match line {
                Line::Change(note, change) => {
                    let is_in = |own: &String| change.contains(&**own);
                    wanted.iter().any(is_in).then_some(note)
                }
                _ => None,
            })
            .collect()
    }

    /// The design as it was at a version.
    pub fn version(&self, revision: u64) -> Result<Document, Lost> {
        let named = self.named.get(&revision);
        if let Some(doc) = named.and_then(|path| self.shelf.read_version(path).ok()) {
            return Ok(doc);
        }
        let mut why = Lost::Gone(revision);
        for part in self.parts.iter().rev() {
            let Some(base) = part.base.as_deref().filter(|_| part.from <= revision) else {
                continue;
            };
            match self.shelf.read_version(base) {
                Ok(doc) => return self.replay(doc, part.from, revision),
                // One before it leads there too.
                Err(error) => why = Lost::Damaged(revision, error.to_string()),
            }
        }
        Err(why)
    }

    /// The design before a change, and after it.
    pub fn step(&self, revision: u64) -> Result<(Document, Document), Lost> {
        let from = revision.checked_sub(1).ok_or(Lost::Gone(revision))?;
        let before = self.version(from)?;
        let after = self.replay(before.clone(), from, revision)?;
        Ok((before, after))
    }

    /// Makes every change between two versions again.
    pub fn replay(&self, doc: Document, from: u64, to: u64) -> Result<Document, Lost> {
        let damaged = |why: String| Lost::Damaged(to, why);
        let start = self
            .parts
            .iter()
            .rposition(|part| part.from <= from)
            .unwrap_or_default();
        let mut doc = doc;
        let mut at = from;
        for part in &self.parts[start..] {
            let Some(log) = part.log.as_deref().filter(|_| at < to) else {
                continue;
            };
            let text = text_of(log).map_err(|error| damaged(error.to_string()))?;
            for line in Lines::of(&text) {
                let Line::Change(note, change) = line else {
                    continue;
                };
                if note.revision <= at {
                    continue;
                }
                if at == to {
                    break;
                }
                if note.revision != at + 1 {
                    return Err(damaged(format!("change {} is missing", at + 1)));
                }
                let change: JsonMap =
                    serde_json::from_str(change).map_err(|error| damaged(error.to_string()))?;
                doc = doc
                    .replay(&change, |asset| self.shelf.restore(asset))
                    .map_err(|error| damaged(error.to_string()))?;
                at = note.revision;
            }
        }
        if at == to {
            Ok(doc)
        } else {
            Err(Lost::Gone(to))
        }
    }
}

fn is_packed(log: &Path) -> bool {
    log.extension().is_some_and(|ending| ending == "gz")
}

/// What a log says, packed or not.
pub(crate) fn text_of(log: &Path) -> io::Result<String> {
    if is_packed(log) {
        unpack(File::open(log)?)
    } else {
        fs::read(log).map(text)
    }
}

/// Whether a log has all of its first line. One that can't be read may have.
pub(crate) fn has_started(log: &Path) -> bool {
    let first = File::open(log).and_then(|file| {
        let file: Box<dyn Read> = if is_packed(log) {
            Box::new(GzDecoder::new(file))
        } else {
            Box::new(file)
        };
        let mut first = Vec::new();
        BufReader::new(file).read_until(b'\n', &mut first)?;
        Ok(first.ends_with(b"\n"))
    });
    first.unwrap_or(true)
}

#[cfg(test)]
#[path = "past_tests.rs"]
mod tests;
