//
//  Zoba
//  windows.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Where browsers are on Windows.

use std::{env, path::PathBuf};

/// Those that can, the usual one first. All of them are Chrome inside.
pub(super) const KNOWN: [(&str, &str); 5] = [
    ("Chrome", "Google/Chrome/Application/chrome.exe"),
    ("Chromium", "Chromium/Application/chrome.exe"),
    ("Edge", "Microsoft/Edge/Application/msedge.exe"),
    ("Brave", "BraveSoftware/Brave-Browser/Application/brave.exe"),
    ("Vivaldi", "Vivaldi/Application/vivaldi.exe"),
];

/// Where programs are on Windows.
pub(crate) fn folders() -> Vec<PathBuf> {
    let all = ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"];
    let all = all.into_iter().filter_map(env::var_os);
    all.map(PathBuf::from).collect()
}
