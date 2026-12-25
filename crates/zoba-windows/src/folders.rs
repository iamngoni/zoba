//
//  Zoba
//  folders.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Where Windows keeps the user's things. They may be on another disk, in
//! `OneDrive` or on a network, so nothing but Windows itself can say.

use std::{ffi::OsString, os::windows::ffi::OsStringExt as _, path::PathBuf};

use windows::{
    Win32::UI::Shell::{
        FOLDERID_Documents, FOLDERID_LocalAppData, FOLDERID_ProgramFiles, FOLDERID_ProgramFilesX86,
        FOLDERID_SkyDrive, KF_FLAG_DONT_VERIFY, SHGetKnownFolderPath,
    },
    core::GUID,
};

use crate::handle::Given;

/// A folder Windows knows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Folder {
    /// What programs keep on this PC, and don't take to others.
    LocalAppData,
    /// The user's documents.
    Documents,
    /// The user's `OneDrive`, when there is one.
    OneDrive,
    /// Where programs are that everybody can use.
    ProgramFiles,
    /// The same for those of 32 bits.
    ProgramFilesX86,
}

impl Folder {
    const fn id(self) -> GUID {
        match self {
            Self::LocalAppData => FOLDERID_LocalAppData,
            Self::Documents => FOLDERID_Documents,
            Self::OneDrive => FOLDERID_SkyDrive,
            Self::ProgramFiles => FOLDERID_ProgramFiles,
            Self::ProgramFilesX86 => FOLDERID_ProgramFilesX86,
        }
    }
}

/// Where a folder is. It may not be there yet. `None` when Windows doesn't
/// know one.
#[must_use]
pub fn folder(own: Folder) -> Option<PathBuf> {
    let id = own.id();
    // SAFETY: the ID is read while this runs, and it is about this user.
    let path = unsafe { SHGetKnownFolderPath(&raw const id, KF_FLAG_DONT_VERIFY, None) }.ok()?;
    let _given = Given(path.0.cast());
    // SAFETY: it was just made, ends with a zero, and goes after this.
    let path = OsString::from_wide(unsafe { path.as_wide() });
    (!path.is_empty()).then(|| path.into())
}

#[cfg(test)]
#[path = "folders_tests.rs"]
mod tests;
