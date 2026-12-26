//
//  Zoba
//  trash.rs
//
//  Created by Ngonidzashe Mangudya on 26/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Throws files away so that they can be had back. Each system has its own
//! place for that, and people look for them there.

mod folder;
#[cfg_attr(target_os = "macos", path = "trash/mac.rs")]
#[cfg_attr(target_os = "linux", path = "trash/linux.rs")]
#[cfg_attr(windows, path = "trash/windows.rs")]
mod system;

use std::{
    fs, io,
    path::{Path, PathBuf},
};

use crate::disk::move_new;

/// Where files go that are thrown away.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Trash {
    /// Where the person at this computer looks for them: the Trash, or the
    /// Recycle Bin on Windows.
    System,
    /// A folder, for whoever only tries something.
    Folder(PathBuf),
}

impl Trash {
    /// Throws a file away. What can't be had back again stays where it is.
    pub(crate) fn throw(&self, path: &Path, now: i64) -> io::Result<Thrown> {
        let there = match self {
            Self::System => system::throw(path, now)?,
            Self::Folder(folder) => folder::throw(folder, path, path, now)?,
        };
        Ok(Thrown {
            path: path.to_owned(),
            there,
        })
    }
}

/// A file that was thrown away.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Thrown {
    /// Where it was.
    pub path: PathBuf,
    there: There,
}

/// Where such a file is.
#[derive(Clone, Debug, PartialEq, Eq)]
enum There {
    /// In a folder. There may be a note about it.
    File { at: PathBuf, note: Option<PathBuf> },
    /// Where only Windows itself gets it out again.
    #[cfg(windows)]
    Binned(zoba_windows::Binned),
}

impl Thrown {
    /// Puts the file back where it was. Another one that is there by now
    /// stays.
    pub(crate) fn put_back(&self) -> io::Result<()> {
        if let Some(folder) = self.path.parent() {
            fs::create_dir_all(folder)?;
        }
        match &self.there {
            There::File { at, note } => {
                move_new(at, &self.path)?;
                if let Some(note) = note {
                    // Without its file, a note says nothing.
                    let _ = fs::remove_file(note);
                }
                Ok(())
            }
            #[cfg(windows)]
            There::Binned(own) => own.put_back(&self.path),
        }
    }
}

#[cfg(test)]
#[path = "trash_tests.rs"]
mod tests;
