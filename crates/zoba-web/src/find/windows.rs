//
//  Zoba
//  windows.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Where browsers are on Windows.

use std::path::PathBuf;

use zoba_windows::{Folder, folder};

/// Those that can, the usual one first. All of them are Chrome inside.
pub(super) const KNOWN: [(&str, &str); 9] = [
    ("Chrome", r"Google\Chrome\Application\chrome.exe"),
    ("Chromium", r"Chromium\Application\chrome.exe"),
    // Every Windows has this one.
    ("Edge", r"Microsoft\Edge\Application\msedge.exe"),
    (
        "Brave",
        r"BraveSoftware\Brave-Browser\Application\brave.exe",
    ),
    ("Vivaldi", r"Vivaldi\Application\vivaldi.exe"),
    ("Chrome Beta", r"Google\Chrome Beta\Application\chrome.exe"),
    ("Chrome Dev", r"Google\Chrome Dev\Application\chrome.exe"),
    ("Chrome Canary", r"Google\Chrome SxS\Application\chrome.exe"),
    (
        "Chrome for Testing",
        r"Google\Chrome for Testing\Application\chrome.exe",
    ),
];

/// Where programs are on Windows: for everybody, and for the user.
pub(crate) fn folders() -> Vec<PathBuf> {
    let all = [
        Folder::ProgramFiles,
        Folder::ProgramFilesX86,
        Folder::LocalAppData,
    ];
    all.into_iter().filter_map(folder).collect()
}
