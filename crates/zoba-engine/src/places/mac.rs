//
//  Zoba
//  mac.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Where Zoba keeps things on a Mac.

use std::path::Path;

use super::Places;
use crate::Trash;

pub(super) const BACKED_UP: &str = "Backed up to iCloud Drive";

pub(super) fn in_home(home: &Path) -> Places {
    let library = home.join("Library");
    Places {
        data: library.join("Application Support/Zoba"),
        cache: library.join("Caches/Zoba"),
        backups: Some(library.join("Mobile Documents/com~apple~CloudDocs/Zoba Backups")),
        designs: home.join("Documents/Zoba"),
        trash: Trash::Folder(home.join(".Trash")),
    }
}

pub(super) fn of_user() -> Option<Places> {
    let home = std::env::home_dir()?;
    Some(Places {
        trash: Trash::System,
        ..in_home(&home)
    })
}
