//
//  Zoba
//  windows.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Where Zoba keeps things on Windows.

use std::path::Path;

use super::Places;

pub(super) const BACKED_UP: &str = "Backed up";

pub(super) fn in_home(home: &Path) -> Places {
    let data = home.join("AppData/Local/Zoba");
    Places {
        backups: Some(data.join("Backups")),
        data,
        designs: home.join("Documents/Zoba"),
    }
}

pub(super) fn of_user() -> Option<Places> {
    std::env::home_dir().map(|home| in_home(&home))
}
