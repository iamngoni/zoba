//
//  Zoba
//  places.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Where Zoba keeps things on this Mac.

use std::path::{Path, PathBuf};

/// The folders Zoba uses besides your own.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Places {
    /// Its own folder: history, fonts and settings.
    pub data: PathBuf,
    /// Where copies of changed designs go. They are only made while the
    /// folder this is in exists, so none are when iCloud Drive is off.
    pub backups: Option<PathBuf>,
    /// Where designs go that belong to no project.
    pub designs: PathBuf,
}

impl Places {
    /// The places for whoever has this home folder.
    #[must_use]
    pub fn in_home(home: &Path) -> Self {
        let library = home.join("Library");
        Self {
            data: library.join("Application Support/Zoba"),
            backups: Some(library.join("Mobile Documents/com~apple~CloudDocs/Zoba Backups")),
            designs: home.join("Documents/Zoba"),
        }
    }

    /// The places for the person using this Mac.
    #[must_use]
    pub fn of_user() -> Option<Self> {
        std::env::home_dir().map(|home| Self::in_home(&home))
    }

    /// Where fonts are that were downloaded.
    #[must_use]
    pub fn fonts(&self) -> PathBuf {
        self.data.join("Fonts")
    }

    /// Where the history of every design is.
    #[must_use]
    pub fn history(&self) -> PathBuf {
        self.data.join("History")
    }
}
