//
//  Zoba
//  disk.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! A design's file: reading it, noticing when another program writes it, and
//! putting a new version in its place.

use std::{
    ffi::OsString,
    fs::{self, File, FileTimes, Metadata, OpenOptions},
    io::{self, Read, Write},
    os::{
        darwin::fs::FileTimesExt,
        macos::fs::MetadataExt,
        unix::ffi::{OsStrExt, OsStringExt},
    },
    path::{Path, PathBuf},
    thread,
    time::Duration,
};

use rustix::fs::{CopyfileFlags, copyfile_state_alloc, copyfile_state_free, fcopyfile, getpath};

use crate::shelf::{part_ending, sweep};

/// The biggest file Zoba opens.
const MOST: u64 = 2 << 30;

/// Set on a file that was locked in Finder.
const LOCKED: u32 = 0x2;

/// What tells one version of a file from another without reading it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Stamp {
    /// The file itself, whatever it is called.
    inode: (u64, u64),
    size: u64,
    modified: (i64, i64),
}

impl Stamp {
    fn of(meta: &Metadata) -> Self {
        Self {
            inode: (meta.st_dev(), meta.st_ino()),
            size: meta.st_size(),
            modified: (meta.st_mtime(), meta.st_mtime_nsec()),
        }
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
            let mut handle = File::open(path)?;
            let before = Stamp::of(&handle.metadata()?);
            if before.size > MOST {
                return Err(io::ErrorKind::FileTooLarge.into());
            }
            let mut bytes = Vec::new();
            handle.read_to_end(&mut bytes)?;
            let stamp = Stamp::of(&handle.metadata()?);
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
            stamp: Stamp::of(&handle.metadata()?),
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
    pub fn is(&self, meta: &Metadata) -> bool {
        self.stamp.inode == Stamp::of(meta).inode
    }

    /// Looks at what has become of the file.
    pub fn look(&self) -> Look {
        match fs::metadata(&self.path) {
            Ok(meta) if Stamp::of(&meta) == self.stamp => Look::Same,
            Ok(_) => Look::Changed,
            Err(_) => self.whereabouts().map_or(Look::Gone, Look::Moved),
        }
    }

    /// Where the file has gone, unless it was deleted.
    fn whereabouts(&self) -> Option<PathBuf> {
        let path = getpath(&self.handle).ok()?.into_bytes();
        let path = PathBuf::from(OsString::from_vec(path));
        let trashed = path
            .components()
            .any(|part| matches!(part.as_os_str().as_bytes(), b".Trash" | b".Trashes"));
        let there = fs::metadata(&path).is_ok_and(|meta| self.is(&meta));
        (there && !trashed).then_some(path)
    }

    /// Puts a new version in the file's place in one step, so that nobody
    /// ever sees half of it. Rights, tags and the day it was made stay.
    pub fn replace(&mut self, bytes: &[u8]) -> io::Result<()> {
        let old = fs::metadata(&self.path).ok();
        // Putting another in its place would go around both of these.
        let kept = old.as_ref().and_then(|old| match old {
            old if old.st_flags() & LOCKED != 0 => Some("it is locked in Finder"),
            old if old.permissions().readonly() => Some("it may only be read"),
            _ => None,
        });
        if let Some(why) = kept {
            return Err(io::Error::new(io::ErrorKind::PermissionDenied, why));
        }
        let mut beside = OsString::from(self.hidden());
        beside.push(part_ending());
        let beside = self.path.with_file_name(beside);
        let written = self
            .write_beside(&beside, old.as_ref(), bytes)
            .and_then(|()| fs::rename(&beside, &self.path));
        if let Err(error) = written {
            let _ = fs::remove_file(&beside);
            return Err(error);
        }
        // Without this the new name may not survive a power cut.
        if let Some(folder) = self.path.parent().and_then(|dir| File::open(dir).ok()) {
            let _ = settle(&folder);
        }
        self.handle = File::open(&self.path)?;
        self.stamp = Stamp::of(&self.handle.metadata()?);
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
            // A disk that can't hold tags or rights still holds the design,
            // so none of these may stop it.
            let _ = copy_tags(&self.handle, &file);
            let _ = file.set_permissions(old.permissions());
            if let Ok(made) = old.created() {
                let _ = file.set_times(FileTimes::new().set_created(made));
            }
        }
        file.write_all(bytes)?;
        settle(&file)
    }
}

/// Copies who may do what with a file, and Finder's tags on it.
fn copy_tags(from: &File, to: &File) -> rustix::io::Result<()> {
    let state = copyfile_state_alloc()?;
    // SAFETY: both files are open for as long as this runs. The state was made
    // just now, and is freed once, after its last use.
    unsafe {
        let copied = fcopyfile(from, to, state, CopyfileFlags::ACL | CopyfileFlags::XATTR);
        copied.and(copyfile_state_free(state))
    }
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
