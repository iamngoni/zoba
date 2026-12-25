//
//  Zoba
//  aside.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Files that are in use on Windows.
//!
//! A program that runs can't be written over there, and can't be deleted. But it
//! can get another name, and goes on under that. So the new one gets the name,
//! and the old one goes when nobody runs it any more.

use std::{
    fs, io,
    path::{Path, PathBuf},
};

/// How the names of files end that are aside.
const ENDING: &str = "old";

/// Files that got another name, and how to give them back their own.
#[derive(Debug, Default)]
pub(crate) struct Aside(Vec<(PathBuf, PathBuf)>);

impl Aside {
    /// Puts one aside, and says where it is then.
    pub(crate) fn put(&mut self, own: &Path) -> io::Result<PathBuf> {
        let mut names = (1..1000).map(|at| own.with_added_extension(format!("{at}.{ENDING}")));
        // Some may be there that are still in use from the last time.
        let aside = names.find(|name| !name.exists());
        let aside = aside.ok_or(io::ErrorKind::AlreadyExists)?;
        fs::rename(own, &aside)?;
        self.0.push((own.to_owned(), aside.clone()));
        Ok(aside)
    }

    /// Gives all of them their names back, over whatever has them now.
    pub(crate) fn back(self) {
        for (own, aside) in self.0.into_iter().rev() {
            let _ = fs::rename(aside, own);
        }
    }

    /// Deletes those in a folder that nobody uses any more.
    pub(crate) fn tidy(folder: &Path) {
        for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
            if is_aside(&entry.path()) {
                let _ = fs::remove_file(entry.path());
            }
        }
    }
}

/// Whether a name was given to a file here, such as `zoba.exe.1.old`.
fn is_aside(path: &Path) -> bool {
    let name = path.file_name().and_then(|name| name.to_str());
    let own = name.and_then(|name| name.strip_suffix(ENDING)?.strip_suffix('.'));
    let number = own.and_then(|own| own.rsplit_once('.')).map(|(_, own)| own);
    number.is_some_and(|number| number.parse::<u16>().is_ok())
}

#[cfg(test)]
#[path = "aside_tests.rs"]
mod tests;
