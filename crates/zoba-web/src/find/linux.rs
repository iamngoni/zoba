//
//  Zoba
//  linux.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Where browsers are on Linux.

use std::{env, path::PathBuf};

/// Those that can, the usual one first. All of them are Chrome inside. Some
/// have another name in some distributions.
pub(super) const KNOWN: [(&str, &str); 14] = [
    ("Chrome", "google-chrome-stable"),
    ("Chromium", "chromium"),
    ("Edge", "microsoft-edge-stable"),
    ("Brave", "brave-browser"),
    ("Vivaldi", "vivaldi-stable"),
    ("Chrome", "google-chrome"),
    ("Chromium", "chromium-browser"),
    ("Edge", "microsoft-edge"),
    ("Brave", "brave"),
    ("Vivaldi", "vivaldi"),
    ("Chrome Beta", "google-chrome-beta"),
    ("Chrome Dev", "google-chrome-unstable"),
    ("Chrome Canary", "google-chrome-canary"),
    ("Chrome for Testing", "chrome-for-testing"),
];

/// Where programs are on Linux.
pub(crate) fn folders() -> Vec<PathBuf> {
    let path = env::var_os("PATH").unwrap_or_default();
    let mut all: Vec<PathBuf> = env::split_paths(&path).collect();
    // An app that is opened from a menu may not know all of them.
    let usual = ["/usr/local/bin", "/usr/bin", "/snap/bin"].map(PathBuf::from);
    for folder in usual {
        if !all.contains(&folder) {
            all.push(folder);
        }
    }
    all
}
