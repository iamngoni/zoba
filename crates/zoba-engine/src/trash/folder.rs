//
//  Zoba
//  folder.rs
//
//  Created by Ngonidzashe Mangudya on 26/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! A folder with what was thrown away, as desktops on Linux have it: the
//! files, and a note for each that says where it was and when it went.
//!
//! <https://specifications.freedesktop.org/trash-spec/latest/>

use std::{
    fmt::Write as _,
    fs::{self, DirBuilder, OpenOptions},
    io::{self, Write as _},
    path::Path,
};

use jiff::tz::TimeZone;

use super::There;
use crate::{disk::move_new, who::moment};

/// How many files of the same name there can be.
const MOST: u32 = 10_000;

/// How much of a file's name is used, in bytes. The number and the ending of
/// its note have to fit behind it.
const LONGEST: usize = 200;

/// Puts a file in such a folder. `said` is what the note says about where it
/// was.
pub(super) fn throw(trash: &Path, path: &Path, said: &Path, now: i64) -> io::Result<There> {
    let [files, notes] = ["files", "info"].map(|own| trash.join(own));
    make(&files)?;
    make(&notes)?;
    let time = moment(now).to_zoned_datetime(TimeZone::system());
    let words = format!(
        "[Trash Info]\nPath={}\nDeletionDate={}\n",
        escaped(said),
        time.strftime("%Y-%m-%dT%H:%M:%S")
    );
    for number in 1..=MOST {
        let name = numbered(path, number);
        let (at, note) = (files.join(&name), notes.join(format!("{name}.trashinfo")));
        // Whoever makes the note has the name. So it comes first.
        let made = write_new(&note, &words).and_then(|()| {
            move_new(path, &at).inspect_err(|_| {
                let _ = fs::remove_file(&note);
            })
        });
        match made {
            Ok(()) => {
                let note = Some(note);
                return Ok(There::File { at, note });
            }
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
            Err(error) => return Err(error),
        }
    }
    Err(io::Error::other(
        "there are too many files of that name in it",
    ))
}

/// Makes a folder that is nobody else's business.
fn make(folder: &Path) -> io::Result<()> {
    let mut how = DirBuilder::new();
    how.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut how, 0o700);
    how.create(folder)
}

fn write_new(path: &Path, words: &str) -> io::Result<()> {
    let mut file = OpenOptions::new().write(true).create_new(true).open(path)?;
    file.write_all(words.as_bytes()).inspect_err(|_| {
        let _ = fs::remove_file(path);
    })
}

/// What a file is called among the others: "home.zob", and after that
/// "home 2.zob".
fn numbered(path: &Path, number: u32) -> String {
    let stem = path.file_stem().unwrap_or_default().to_string_lossy();
    let mut name = stem[..stem.floor_char_boundary(LONGEST)].to_owned();
    if number > 1 {
        let _ = write!(name, " {number}");
    }
    if let Some(ending) = path.extension() {
        let _ = write!(name, ".{}", ending.to_string_lossy());
    }
    name
}

/// A path as it is in an address, but with its slashes.
fn escaped(path: &Path) -> String {
    let mut all = String::new();
    for own in path.as_os_str().as_encoded_bytes() {
        if own.is_ascii_alphanumeric() || b"/-_.~".contains(own) {
            all.push(char::from(*own));
        } else {
            let _ = write!(all, "%{own:02X}");
        }
    }
    all
}

#[cfg(test)]
#[path = "folder_tests.rs"]
mod tests;
