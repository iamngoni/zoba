//
//  Zoba
//  find.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Looks for a browser that can show pages for Zoba.

#[cfg_attr(target_os = "macos", path = "find/mac.rs")]
#[cfg_attr(target_os = "linux", path = "find/linux.rs")]
#[cfg_attr(windows, path = "find/windows.rs")]
mod system;

use std::path::PathBuf;

use self::system::KNOWN;
pub(crate) use self::system::folders;

/// The first browser in some folders with programs, and what it is called.
pub(crate) fn browser(folders: &[PathBuf]) -> Option<(&'static str, PathBuf)> {
    KNOWN.iter().find_map(|(name, program)| {
        let mut paths = folders.iter().map(|folder| folder.join(program));
        Some((*name, paths.find(|path| path.is_file())?))
    })
}

/// Where Chromium is in a folder with programs.
#[cfg(test)]
pub(crate) const CHROMIUM: &str = KNOWN[1].1;

#[cfg(test)]
#[path = "find_tests.rs"]
mod tests;
