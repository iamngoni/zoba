//
//  Zoba
//  windows.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What Windows knows about files. For now that is only what is needed to start.

use std::{
    fs::{File, Metadata},
    io,
    os::windows::fs::MetadataExt as _,
    path::{Path, PathBuf},
    time::SystemTime,
};

use super::Stamp;

pub(super) fn stamp(meta: &Metadata) -> Stamp {
    // Windows counts tenths of microseconds.
    let written = i64::try_from(meta.last_write_time()).unwrap_or(i64::MAX);
    Stamp {
        inode: (0, meta.creation_time()),
        size: meta.file_size(),
        modified: (written / 10_000_000, written % 10_000_000 * 100),
    }
}

/// Where an open file is now. Zoba can't ask that on Windows yet.
pub(super) const fn path_of(_: &File) -> Option<PathBuf> {
    None
}

/// Whether something is in the Recycle Bin.
pub(super) fn is_trashed(path: &Path) -> bool {
    path.iter()
        .any(|part| part.eq_ignore_ascii_case("$Recycle.Bin"))
}

/// Why a file isn't to be replaced, apart from its rights.
pub(super) const fn lock_on(_: &Path, _: &Metadata) -> Option<&'static str> {
    None
}

/// Copies who may do what with a file. Zoba can't do that on Windows yet.
#[expect(clippy::unnecessary_wraps, reason = "it can fail elsewhere")]
pub(super) const fn copy_tags(_: &File, _: &File) -> io::Result<()> {
    Ok(())
}

/// Says when a file was made.
pub(super) fn set_created(file: &File, made: SystemTime) {
    use std::{fs::FileTimes, os::windows::fs::FileTimesExt as _};
    let _ = file.set_times(FileTimes::new().set_created(made));
}
