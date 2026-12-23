//
//  Zoba
//  report.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Says what an import couldn't do.

use std::fmt;

/// How many names a note gives before it only counts them.
const NAMED: usize = 3;

/// The most letters of a file's name that a note shows.
const LONGEST: usize = 64;

/// What a note is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum About {
    /// Layers of the design.
    Layers,
    /// Variables of the design.
    Variables,
    /// Files that the design uses.
    Files,
}

/// Something that came out different, and where.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Note {
    /// What is different.
    pub what: String,
    /// What it is about.
    pub about: About,
    /// The names of the first few.
    pub names: Vec<String>,
    /// How many there are.
    pub times: usize,
}

impl fmt::Display for Note {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.what)?;
        if self.names.is_empty() {
            return Ok(());
        }
        let (on, kind) = match self.about {
            About::Layers => ("on ", "layers"),
            About::Variables => ("", "variables"),
            About::Files => ("", "files"),
        };
        let (names, times) = (self.names.join(", "), self.times);
        if times <= NAMED {
            write!(f, " ({on}{names})")
        } else {
            write!(f, " ({on}{times} {kind}, such as {names})")
        }
    }
}

/// What came of an import.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Report {
    /// What came out different from the original.
    pub notes: Vec<Note>,
}

impl Report {
    pub(crate) fn note(&mut self, what: impl Into<String>, layer: &str) {
        self.add(what.into(), About::Layers, layer.to_owned());
    }

    pub(crate) fn variable(&mut self, what: impl Into<String>, name: &str) {
        self.add(what.into(), About::Variables, name.to_owned());
    }

    pub(crate) fn missing(&mut self, file: &str, why: &str) {
        let what = format!("A file couldn't be brought in: {why}");
        self.add(what, About::Files, short(file));
    }

    fn add(&mut self, what: String, about: About, name: String) {
        let known = self
            .notes
            .iter()
            .position(|note| note.what == what && note.about == about);
        let at = known.unwrap_or_else(|| {
            self.notes.push(Note {
                what,
                about,
                names: Vec::new(),
                times: 0,
            });
            self.notes.len() - 1
        });
        let note = &mut self.notes[at];
        note.times += 1;
        if note.names.len() < NAMED && !name.is_empty() && !note.names.contains(&name) {
            note.names.push(name);
        }
    }
}

/// An address without its long tail.
fn short(file: &str) -> String {
    let (path, tail) = file
        .split_once('?')
        .map_or((file, ""), |(path, _)| (path, "…"));
    match path.char_indices().nth(LONGEST) {
        Some((at, _)) => format!("{}…", &path[..at]),
        None => format!("{path}{tail}"),
    }
}

#[cfg(test)]
#[path = "report_tests.rs"]
mod tests;
