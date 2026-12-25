//
//  Zoba
//  find.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Looks for a browser that can show pages for Zoba.

use std::path::PathBuf;

/// Those that can, the usual one first. All of them are Chrome inside.
const KNOWN: [(&str, &str); 9] = [
    ("Chrome", "Google Chrome.app/Contents/MacOS/Google Chrome"),
    ("Chromium", "Chromium.app/Contents/MacOS/Chromium"),
    ("Edge", "Microsoft Edge.app/Contents/MacOS/Microsoft Edge"),
    ("Brave", "Brave Browser.app/Contents/MacOS/Brave Browser"),
    ("Vivaldi", "Vivaldi.app/Contents/MacOS/Vivaldi"),
    (
        "Chrome Beta",
        "Google Chrome Beta.app/Contents/MacOS/Google Chrome Beta",
    ),
    (
        "Chrome Dev",
        "Google Chrome Dev.app/Contents/MacOS/Google Chrome Dev",
    ),
    (
        "Chrome Canary",
        "Google Chrome Canary.app/Contents/MacOS/Google Chrome Canary",
    ),
    (
        "Chrome for Testing",
        "Google Chrome for Testing.app/Contents/MacOS/Google Chrome for Testing",
    ),
];

/// The first browser in some folders with programs, and what it is called.
pub(crate) fn browser(folders: &[PathBuf]) -> Option<(&'static str, PathBuf)> {
    KNOWN.iter().find_map(|(name, program)| {
        let mut paths = folders.iter().map(|folder| folder.join(program));
        Some((*name, paths.find(|path| path.is_file())?))
    })
}

/// Where programs are on a Mac.
pub(crate) fn folders() -> Vec<PathBuf> {
    let own = std::env::home_dir().map(|home| home.join("Applications"));
    let all = [Some(PathBuf::from("/Applications")), own];
    all.into_iter().flatten().collect()
}

#[cfg(test)]
#[path = "find_tests.rs"]
mod tests;
