//
//  Zoba
//  files.rs
//
//  Created by Ngonidzashe Mangudya on 26/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What can be done with a design's file, whether anybody has it open or not:
//! giving it another name, copying it, and throwing it away.

use std::{
    io,
    iter::successors,
    path::{Path, PathBuf},
};

use zoba_file::{IdMaker, file_title};

use super::{Engine, cannot_read};
use crate::{
    Author, Design, EngineError, Known, Thrown,
    design::{lock, title_of},
    disk::{Disk, real},
    rooms,
};

/// How long the name of a file gets, in bytes. Every disk takes that, with
/// what comes behind it.
const LONGEST: usize = 200;

impl Engine {
    /// Gives a design's file another name in the folder it is in, and says
    /// where it is then. A design that was called what its file was goes along.
    /// Whoever has it open still has.
    ///
    /// # Errors
    ///
    /// Says why it can't have that name, such as when there is a file already.
    pub fn rename(&self, path: &Path, name: &str) -> Result<PathBuf, EngineError> {
        let _filing = lock(&self.0.filing);
        let path = found(path)?;
        let title = titled(name).ok_or_else(|| EngineError::NoName(name.to_owned()))?;
        let to = beside(&path, &title);
        if to == path {
            return Ok(path);
        }
        self.borrow(&path, |design| {
            design.move_to_new(&to)?;
            Ok(design.path())
        })
    }

    /// Makes a copy of a design beside it, as it is now, and says where that
    /// is. The copy is a design of its own, and nobody has it open.
    ///
    /// # Errors
    ///
    /// Says why it can't be made.
    pub fn duplicate(&self, path: &Path) -> Result<PathBuf, EngineError> {
        let _filing = lock(&self.0.filing);
        let path = found(path)?;
        let doc = self.borrow(&path, |design| Ok(design.now().doc))?;
        let title = title_of(&path);
        let used = doc.references().assets;
        let mut file = doc.to_file(|asset| used.contains(asset));
        file.header.id = IdMaker::default().next(|id| id == doc.id());
        let is_called_so = *file.header.name == *title;
        for name in copies(&title) {
            let to = beside(&path, &name);
            if to.exists() {
                continue;
            }
            if is_called_so {
                file.header.name = name.into();
            }
            match Disk::create(&to, zoba_file::write(&file).as_bytes()) {
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
                Err(error) => return Err(EngineError::Disk(to, error)),
                Ok(_) => {
                    let known = Known {
                        path: to.clone(),
                        name: file.header.name,
                        opened: self.now(),
                        is_left_out: false,
                    };
                    let room = rooms::room(&self.places().history(), file.header.id, &to);
                    rooms::remember(&room, &known)
                        .map_err(|error| EngineError::Disk(room, error))?;
                    return Ok(to);
                }
            }
        }
        // There is always another number.
        Err(EngineError::Taken(path))
    }

    /// Leaves a design out of the [recent](Self::recent) ones, until somebody
    /// opens it again. Its file stays where it is.
    ///
    /// # Errors
    ///
    /// Says why that can't be noted.
    pub fn leave_out(&self, path: &Path) -> Result<(), EngineError> {
        self.list(path, true)
    }

    /// Has a design among the [recent](Self::recent) ones again.
    ///
    /// # Errors
    ///
    /// Says why that can't be noted.
    pub fn take_back_in(&self, path: &Path) -> Result<(), EngineError> {
        self.list(path, false)
    }

    fn list(&self, path: &Path, is_left_out: bool) -> Result<(), EngineError> {
        let history = self.places().history();
        rooms::leave_out(&history, path, is_left_out)
            .map_err(|error| EngineError::Disk(path.to_owned(), error))
    }

    /// Throws a design's file away, so that it can be [had
    /// back](Self::put_back). It is closed for everybody who has it open, and
    /// what they did is in the file.
    ///
    /// # Errors
    ///
    /// Says why it stays where it is.
    pub fn throw_away(&self, path: &Path) -> Result<Thrown, EngineError> {
        let _filing = lock(&self.0.filing);
        let path = found(path)?;
        let open = || {
            let mut all = self.0.designs().into_iter();
            all.find(|design| design.is_at(&path))
        };
        if let Some(design) = open() {
            // What can't be saved is in its history, which stays.
            let _ = design.save_quietly();
        }
        // Nobody opens it from here on.
        let opening = lock(&self.0.opening);
        let thrown = self.places().trash.throw(&path, self.now());
        let thrown = thrown.map_err(|error| EngineError::Disk(path.clone(), error))?;
        if let Some(design) = open() {
            design.release_all();
        }
        drop(opening);
        self.0.sweep();
        Ok(thrown)
    }

    /// Puts a design back that was thrown away. Its history is still there.
    ///
    /// # Errors
    ///
    /// Says why it can't come back, such as when there is another file by now,
    /// or the Trash was emptied.
    pub fn put_back(&self, thrown: &Thrown) -> Result<(), EngineError> {
        let _filing = lock(&self.0.filing);
        let path = thrown.path.clone();
        thrown.put_back().map_err(|error| match error.kind() {
            io::ErrorKind::AlreadyExists => EngineError::Taken(path),
            io::ErrorKind::NotFound => EngineError::Missing(path),
            _ => EngineError::Disk(path, error),
        })
    }

    /// Does something with a design that nobody may have open. It is saved
    /// after that. Whoever calls this has `filing`.
    fn borrow<T>(
        &self,
        path: &Path,
        work: impl FnOnce(&Design) -> Result<T, EngineError>,
    ) -> Result<T, EngineError> {
        let opening = lock(&self.0.opening);
        let design = self.0.open_at(path)?;
        design.hold(Author::Zoba.key());
        drop(opening);
        let done = work(&design);
        self.abandon(&design, &Author::Zoba);
        done
    }
}

/// Where a design's file really is.
fn found(path: &Path) -> Result<PathBuf, EngineError> {
    real(path).map_err(|error| cannot_read(path, error))
}

/// What somebody typed, as the name of a design's file without its ending.
/// `None` when nothing is left of it.
fn titled(name: &str) -> Option<String> {
    let clean = file_title(name);
    let clean = match clean
        .len()
        .checked_sub(4)
        .and_then(|at| clean.split_at_checked(at))
    {
        Some((title, ending)) if ending.eq_ignore_ascii_case(".zob") => title,
        _ => &*clean,
    };
    let title = file_title(&clean[..clean.floor_char_boundary(LONGEST)]);
    (!title.is_empty()).then_some(title)
}

/// Where a file is with another name in the same folder. Its ending stays.
fn beside(path: &Path, title: &str) -> PathBuf {
    let ending = path.extension().unwrap_or_default().to_string_lossy();
    let is_own = ending.eq_ignore_ascii_case("zob");
    let ending = if is_own { &*ending } else { "zob" };
    path.with_file_name(format!("{title}.{ending}"))
}

/// What copies of a design are called, one after the other: "Home copy" and
/// "Home copy 2". Those of "Home copy" go on from there.
fn copies(title: &str) -> impl Iterator<Item = String> {
    let numbered = title.rsplit_once(" copy").and_then(|(own, rest)| {
        let number = match rest {
            "" => 1,
            rest => rest.strip_prefix(' ')?.parse::<u32>().ok()?,
        };
        (!own.is_empty()).then_some((own, number))
    });
    let (own, number) = numbered.unwrap_or((title, 0));
    let own = own[..own.floor_char_boundary(LONGEST)].to_owned();
    let numbers = successors(number.checked_add(1), |number| number.checked_add(1));
    numbers.map(move |number| match number {
        1 => format!("{own} copy"),
        _ => format!("{own} copy {number}"),
    })
}

#[cfg(test)]
#[path = "files_tests.rs"]
mod tests;
