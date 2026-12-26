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

use std::{
    env,
    fs::File,
    io::Read as _,
    path::{Path, PathBuf},
};

use self::system::KNOWN;
pub(crate) use self::system::folders;

/// A browser that is there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Found {
    /// What it is called.
    pub name: &'static str,
    pub program: PathBuf,
    /// What keeps it apart from most files.
    pub kept: Option<Kept>,
}

/// How a browser is kept apart from the files of whoever uses it. On Linux
/// some come in a box of their own.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Kept {
    /// Where it can keep things all the same.
    pub folder: PathBuf,
    /// Why it can't open a file that is there, for people.
    pub why: String,
}

/// The first browser in some folders with programs. One that sees every file
/// comes before all that don't.
pub(crate) fn browser(folders: &[PathBuf]) -> Option<Found> {
    let mut boxed = None;
    for (name, program) in KNOWN {
        for program in folders.iter().map(|folder| folder.join(program)) {
            if !program.is_file() || is_stand_in(&program) {
                continue;
            }
            let kept = kept(name, &program);
            let is_free = kept.is_none();
            let own = Found {
                name,
                program,
                kept,
            };
            if is_free {
                return Some(own);
            }
            boxed.get_or_insert(own);
        }
    }
    boxed
}

/// What keeps a browser apart, if anything does.
fn kept(name: &str, program: &Path) -> Option<Kept> {
    let home = env::home_dir()?;
    let own = program.file_name()?;
    // All snaps are other names of the program that starts them, which has
    // another name itself on some systems.
    let leads_to = program.canonicalize().ok()?;
    if ["snap", "snapd"]
        .iter()
        .any(|name| leads_to.ends_with(name))
    {
        return Some(Kept {
            folder: home.join("snap").join(own).join("common"),
            why: format!(
                "{name} is a snap, so it only sees files in your home folder that aren't hidden"
            ),
        });
    }
    let is_flatpak = program.parent()?.ends_with("flatpak/exports/bin");
    is_flatpak.then(|| Kept {
        folder: home.join(".var/app").join(own).join("cache"),
        why: format!("{name} is a Flatpak, so it only sees some folders, such as Downloads"),
    })
}

/// Whether a program only starts a snap, or says how to get it. Ubuntu has one
/// for Chromium. The snap itself is found without it.
fn is_stand_in(program: &Path) -> bool {
    let mut start = Vec::new();
    let read = File::open(program).and_then(|own| own.take(4096).read_to_end(&mut start));
    read.is_ok() && start.starts_with(b"#!") && {
        String::from_utf8_lossy(&start).contains("/snap/bin/")
    }
}

/// Where a browser is in a folder with programs, for tests that put one there.
#[cfg(test)]
pub(crate) fn place_of(name: &str) -> Option<&'static str> {
    let own = KNOWN.iter().find(|(own, _)| *own == name);
    own.map(|(_, program)| *program)
}

#[cfg(test)]
#[path = "find_tests.rs"]
mod tests;
