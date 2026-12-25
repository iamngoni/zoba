//
//  Zoba
//  trouble.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What can be in the way of an update.

use std::{
    io::{self, ErrorKind},
    path::PathBuf,
};

use thiserror::Error;

use crate::{BadList, Version};

/// Why an update didn't happen.
#[derive(Debug, Error)]
pub enum CantUpdate {
    /// There may be no network, or the other side doesn't answer.
    #[error("GitHub can't be reached: {0}")]
    Unreachable(String),
    /// The other side says no, with the number of its answer.
    #[error("GitHub answered with {0}")]
    Refused(u16),
    /// Somebody else made the list, or it was changed on the way.
    #[error("what is said to be new isn't signed by those who make Zoba")]
    NotSigned,
    /// The list makes no sense.
    #[error("the list of what is new can't be used: {0}")]
    BadList(#[from] BadList),
    /// The file isn't the one the list means.
    #[error("what arrived isn't what was published")]
    Damaged,
    /// The new version arrived, and doesn't work here.
    #[error("{0}")]
    Unfit(String),
    /// This Zoba can't take the place of itself.
    #[error("{0}")]
    Stuck(#[from] Stuck),
    /// Another one is busy with the same.
    #[error("another Zoba is updating itself right now")]
    Busy,
    /// Somebody said so.
    #[error("it was stopped")]
    Stopped,
    /// The disk is full.
    #[error("there isn't enough room on the disk")]
    NoRoom,
    /// macOS guards apps against everybody but their makers.
    #[error(
        "macOS doesn't let it. Allow it in the System Settings, under Privacy & Security and \
         then App Management"
    )]
    Guarded,
    /// Something is in the way on this computer.
    #[error("{0}")]
    Broken(io::Error),
}

impl CantUpdate {
    /// Whether the same may go well a moment later.
    #[must_use]
    pub const fn is_passing(&self) -> bool {
        matches!(
            self,
            Self::Unreachable(_) | Self::Refused(408 | 429 | 500..=599)
        )
    }
}

impl From<ureq::Error> for CantUpdate {
    fn from(error: ureq::Error) -> Self {
        Self::Unreachable(error.to_string())
    }
}

impl From<io::Error> for CantUpdate {
    fn from(error: io::Error) -> Self {
        match error.kind() {
            ErrorKind::StorageFull | ErrorKind::QuotaExceeded => Self::NoRoom,
            _ => Self::Broken(error),
        }
    }
}

/// Why a Zoba can't take the place of itself, however new the other is.
#[derive(Clone, Debug, Error, PartialEq, Eq)]
pub enum Stuck {
    /// Nobody knows what is different about it.
    #[error("this Zoba was built from its source code")]
    OwnBuild,
    /// macOS runs what was only just downloaded from somewhere else.
    #[error("Zoba runs from where it was downloaded. Move it to the Applications folder")]
    NotMoved,
    /// Nothing on it can be changed.
    #[error("Zoba runs from its disk image. Drag it to the Applications folder")]
    OnImage,
    /// It was unpacked, and runs from there.
    #[error("Zoba isn't installed. Run install.sh in {0}")]
    NotInstalled(PathBuf),
    /// It belongs to another user, or to the system.
    #[error("you can't change what is in {0}")]
    NotAllowed(PathBuf),
    /// It is made for other computers.
    #[error("Zoba {0} isn't made for this kind of computer")]
    NothingHere(Version),
    /// It was tried, and didn't work here.
    #[error("Zoba {0} doesn't work here: {1}")]
    Unfit(Version, String),
}

#[cfg(test)]
#[path = "trouble_tests.rs"]
mod tests;
