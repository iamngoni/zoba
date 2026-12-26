//
//  Zoba
//  trouble.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What can be wrong with an open design, in words.

use std::{fmt, path::PathBuf, sync::Arc};

use thiserror::Error;
use zoba_file::{Name, NotZob};

/// Something that keeps a design from being saved or kept safe. Work goes on
/// all the same, and Zoba keeps trying.
#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum Trouble {
    /// Its file was deleted, or is in the Trash.
    #[error("its file is gone. Saving it puts the file back")]
    Gone,
    /// Another program wrote something else to its file.
    #[error("its file can't be used: {0}. Zoba leaves the file alone until that is mended")]
    Unreadable(Arc<str>),
    /// Its file can't be written.
    #[error("it can't be saved: {0}. The changes are safe in its history")]
    Unsaved(Arc<str>),
    /// Its history can't be written.
    #[error("its history can't be written: {0}")]
    NoHistory(Arc<str>),
    /// It can't be copied to iCloud Drive.
    #[error("it can't be backed up: {0}")]
    NoBackup(Arc<str>),
    /// A library can't be opened.
    #[error("its library `{0}` can't be used: {1}")]
    Library(Name, Arc<str>),
}

/// Everything that is wrong with one design. There can be one of each kind.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Troubles {
    pub file: Option<Trouble>,
    pub history: Option<Trouble>,
    pub backup: Option<Trouble>,
    pub libraries: Vec<Trouble>,
}

impl Troubles {
    pub fn all(&self) -> Vec<Trouble> {
        let one = [&self.file, &self.history, &self.backup];
        let one = one.into_iter().flatten();
        one.chain(&self.libraries).cloned().collect()
    }
}

/// Why a design can't be opened or made.
#[derive(Debug, Error)]
pub enum EngineError {
    /// There is no such file.
    #[error("there is no file at {}", .0.display())]
    Missing(PathBuf),
    /// There is one already, and a new design doesn't replace it.
    #[error("there is already a file at {}", .0.display())]
    Taken(PathBuf),
    /// It holds something else.
    #[error("{} can't be opened: {}", .0.display(), .1)]
    NotZob(PathBuf, NotZob),
    /// Git left both sides of a conflict in it.
    #[error("{} has a git conflict in it. Resolve that first", .0.display())]
    Conflict(PathBuf),
    /// It was made by a version of Zoba that knows more.
    #[error("{} was made by a newer Zoba. Update this one to open it", .0.display())]
    Newer(PathBuf),
    /// No file can have this name.
    #[error("a file can't be called `{0}`")]
    NoName(String),
    /// Everything has to be in its file first, and that can't be.
    #[error("{}: {}", .0.display(), .1)]
    Unsaved(PathBuf, Trouble),
    /// The disk refused.
    #[error("{}: {}", .0.display(), .1)]
    Disk(PathBuf, std::io::Error),
    /// Only one Zoba at a time looks after the designs.
    #[error("Zoba is running already")]
    Running,
}

/// Lists things as people do: "a, b and c".
pub(crate) struct Listed<'a, T>(pub &'a [T]);

impl<T: fmt::Display> fmt::Display for Listed<'_, T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (index, item) in self.0.iter().enumerate() {
            let between = match index {
                0 => "",
                _ if index + 1 == self.0.len() => " and ",
                _ => ", ",
            };
            write!(f, "{between}{item}")?;
        }
        Ok(())
    }
}
