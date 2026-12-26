//
//  Zoba
//  places.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Where Zoba keeps things on this computer. Each system has its own places
//! for that.

#[cfg_attr(target_os = "macos", path = "places/mac.rs")]
#[cfg_attr(target_os = "linux", path = "places/linux.rs")]
#[cfg_attr(windows, path = "places/windows.rs")]
mod system;

use std::path::{Path, PathBuf};

use crate::Trash;

/// What is said about a design that was copied to [`Places::backups`].
pub const BACKED_UP: &str = system::BACKED_UP;

#[cfg(target_os = "linux")]
pub(crate) use self::system::data_of_user;

/// The folders Zoba uses besides your own.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Places {
    /// Its own folder: history, fonts and settings.
    pub data: PathBuf,
    /// Where things are that can go at any time, and come back when they are
    /// needed.
    pub cache: PathBuf,
    /// Where copies of changed designs go. They are only made while the
    /// folder this is in exists, so none are when iCloud Drive is off on a Mac.
    pub backups: Option<PathBuf>,
    /// Where designs go that belong to no project.
    pub designs: PathBuf,
    /// Where designs go that are thrown away.
    pub trash: Trash,
}

impl Places {
    /// The places for whoever has this home folder. Nothing outside of it is
    /// used, so this is for trying things too.
    #[must_use]
    pub fn in_home(home: &Path) -> Self {
        system::in_home(home)
    }

    /// The places for the person using this computer.
    #[must_use]
    pub fn of_user() -> Option<Self> {
        system::of_user()
    }

    /// Where fonts are that were downloaded.
    #[must_use]
    pub fn fonts(&self) -> PathBuf {
        self.data.join("Fonts")
    }

    /// Where the hidden browser that reads web pages keeps what is its own.
    #[must_use]
    pub fn web(&self) -> PathBuf {
        self.cache.join("Web")
    }

    /// Where the history of every design is.
    #[must_use]
    pub fn history(&self) -> PathBuf {
        self.data.join("History")
    }
}
