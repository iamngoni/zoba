//
//  Zoba
//  disk.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! A design's file: reading it, noticing when another program writes it, and
//! putting a new version in its place. What each system has of its own for
//! that is in a file of its own.

#[cfg_attr(target_os = "macos", path = "disk/mac.rs")]
#[cfg_attr(target_os = "linux", path = "disk/linux.rs")]
#[cfg_attr(windows, path = "disk/windows.rs")]
mod system;
#[cfg(unix)]
mod unix;

use std::{
    ffi::OsString,
    fs::{self, File, Metadata, OpenOptions},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    thread,
    time::Duration,
};

#[cfg(windows)]
use self::system::rename_new;
#[cfg(unix)]
use self::unix::rename_new;

pub(crate) use self::system::patiently;
pub use self::system::{real, typed};
use crate::shelf::{part_ending, sweep};

/// The biggest file Zoba opens.
const MOST: u64 = 2 << 30;

/// What tells one version of a file from another without reading it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Stamp {
    /// The file itself, whatever it is called.
    inode: system::Inode,
    size: u64,
    modified: (i64, i64),
}

impl Stamp {
    /// A file that was only just written gets its own moment first, so that
    /// whoever writes it next does so at another.
    fn of(file: &File) -> io::Result<Self> {
        let age = file.metadata()?.modified()?.elapsed().unwrap_or_default();
        let left = system::TICK.saturating_sub(age);
        if !left.is_zero() {
            thread::sleep(left);
        }
        system::stamp_of(file)
    }

    fn at(path: &Path) -> io::Result<Self> {
        system::stamp_at(path)
    }
}

/// What has become of a file since Zoba last read or wrote it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Look {
    /// Nothing.
    Same,
    /// Another program wrote it, or put another file in its place.
    Changed,
    /// It was given another name, or put in another folder.
    Moved(PathBuf),
    /// It isn't there any more, or is in the Trash.
    Gone,
}

/// A file as Zoba last read or wrote it.
#[derive(Debug)]
pub(crate) struct Disk {
    path: PathBuf,
    stamp: Stamp,
    /// Kept open so the file can be found again when it is moved.
    handle: File,
}

impl Disk {
    /// Reads a file.
    pub fn read(path: &Path) -> io::Result<(Self, Vec<u8>)> {
        // Another program may be writing it right now. What was read counts
        // only when the file was the same before and after.
        for _ in 0..50 {
            let mut handle = patiently(|| File::open(path))?;
            let before = Stamp::of(&handle)?;
            if before.size > MOST {
                return Err(io::ErrorKind::FileTooLarge.into());
            }
            let mut bytes = Vec::new();
            handle.read_to_end(&mut bytes)?;
            let stamp = Stamp::of(&handle)?;
            if stamp == before && stamp.size == bytes.len() as u64 {
                let disk = Self {
                    path: path.to_owned(),
                    stamp,
                    handle,
                };
                return Ok((disk, bytes));
            }
            thread::sleep(Duration::from_millis(20));
        }
        Err(io::Error::other("another program keeps writing it"))
    }

    /// Makes a new file. Never writes over one that is there.
    pub fn create(path: &Path, bytes: &[u8]) -> io::Result<Self> {
        let mut file = OpenOptions::new().write(true).create_new(true).open(path)?;
        let written = file.write_all(bytes).and_then(|()| settle(&file));
        if let Err(error) = written {
            let _ = fs::remove_file(path);
            return Err(error);
        }
        let handle = File::open(path)?;
        Ok(Self {
            path: path.to_owned(),
            stamp: Stamp::of(&handle)?,
            handle,
        })
    }

    /// When it was written, in milliseconds since 1970.
    pub const fn modified(&self) -> i64 {
        let (seconds, parts) = self.stamp.modified;
        seconds * 1000 + parts / 1_000_000
    }

    /// Where the file is.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Follows the file to where it is now.
    pub fn follow(&mut self, path: PathBuf) {
        self.path = path;
    }

    /// Whether this is the same file, by whatever name.
    pub fn is(&self, path: &Path) -> bool {
        Stamp::at(path).is_ok_and(|there| self.stamp.inode == there.inode)
    }

    /// Looks at what has become of the file.
    pub fn look(&self) -> Look {
        match Stamp::at(&self.path) {
            Ok(there) if there == self.stamp => Look::Same,
            Ok(_) => Look::Changed,
            Err(_) => self.whereabouts().map_or(Look::Gone, Look::Moved),
        }
    }

    /// Where the file has gone, unless it was deleted.
    fn whereabouts(&self) -> Option<PathBuf> {
        let path = system::path_of(&self.handle)?;
        (self.is(&path) && !system::is_trashed(&path)).then_some(path)
    }

    /// Puts a new version in the file's place in one step, so that nobody
    /// ever sees half of it. Rights, tags and the day it was made stay.
    pub fn replace(&mut self, bytes: &[u8]) -> io::Result<()> {
        let old = fs::metadata(&self.path).ok();
        // Putting another in its place would go around both of these.
        let kept = old.as_ref().and_then(|old| {
            let is_kept = || {
                old.permissions()
                    .readonly()
                    .then_some("it may only be read")
            };
            system::lock_on(&self.path, old).or_else(is_kept)
        });
        if let Some(why) = kept {
            return Err(io::Error::new(io::ErrorKind::PermissionDenied, why));
        }
        let mut beside = OsString::from(self.hidden());
        beside.push(part_ending());
        let beside = self.path.with_file_name(beside);
        let written = self
            .write_beside(&beside, old.as_ref(), bytes)
            .and_then(|()| patiently(|| fs::rename(&beside, &self.path)));
        if let Err(error) = written {
            let _ = fs::remove_file(&beside);
            return Err(error);
        }
        // Without this the new name may not survive a power cut.
        if let Some(folder) = self.path.parent().and_then(|dir| File::open(dir).ok()) {
            let _ = settle(&folder);
        }
        self.handle = File::open(&self.path)?;
        self.stamp = Stamp::of(&self.handle)?;
        Ok(())
    }

    /// What a new version is called while it is being written. It is a hidden
    /// file in the same folder.
    fn hidden(&self) -> String {
        let name = self.path.file_name().unwrap_or_default();
        format!(".{}.", name.to_string_lossy())
    }

    /// Removes what is left of versions that were being written when Zoba
    /// stopped.
    pub fn sweep(&self) {
        if let Some(folder) = self.path.parent() {
            // One that can't be removed is only in the way.
            let _ = sweep(folder, &self.hidden());
        }
    }

    fn write_beside(&self, path: &Path, old: Option<&Metadata>, bytes: &[u8]) -> io::Result<()> {
        let mut file = OpenOptions::new().write(true).create_new(true).open(path)?;
        if let Some(old) = old {
            dress_as(&self.handle, old, &file);
        }
        file.write_all(bytes)?;
        settle(&file)
    }
}

/// Gives a new file the rights and tags of an old one, and the day that was
/// made. A disk that can't hold them still holds the design, so none of these
/// may stop it.
fn dress_as(old: &File, about: &Metadata, new: &File) {
    let _ = system::copy_tags(old, new);
    let _ = new.set_permissions(about.permissions());
    if let Ok(made) = about.created() {
        system::set_created(new, made);
    }
}

/// Moves a file, to another disk too. Another one that is there stays, and
/// this one where it is.
pub(crate) fn move_new(from: &Path, to: &Path) -> io::Result<()> {
    match patiently(|| rename_new(from, to)) {
        Err(error) if error.kind() == io::ErrorKind::CrossesDevices => {
            copy_new(from, to)?;
            patiently(|| fs::remove_file(from)).inspect_err(|_| {
                // It is in one of the two places, whatever happens.
                let _ = fs::remove_file(to);
            })
        }
        done => done,
    }
}

/// Copies a file to where there is none.
fn copy_new(from: &Path, to: &Path) -> io::Result<()> {
    let mut old = patiently(|| File::open(from))?;
    let about = old.metadata()?;
    let mut new = OpenOptions::new().write(true).create_new(true).open(to)?;
    let copied = io::copy(&mut old, &mut new).and_then(|_| {
        dress_as(&old, &about, &new);
        if let Ok(written) = about.modified() {
            let _ = new.set_modified(written);
        }
        settle(&new)
    });
    copied.inspect_err(|_| {
        let _ = fs::remove_file(to);
    })
}

/// Waits until what was written is really on the disk.
pub(crate) fn settle(file: &File) -> io::Result<()> {
    match file.sync_all() {
        // Disks on a network can't promise this.
        Err(error)
            if matches!(
                error.kind(),
                io::ErrorKind::Unsupported | io::ErrorKind::InvalidInput
            ) =>
        {
            Ok(())
        }
        done => done,
    }
}

#[cfg(test)]
#[path = "disk_tests.rs"]
mod tests;
