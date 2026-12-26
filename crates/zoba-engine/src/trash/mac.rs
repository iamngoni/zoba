//
//  Zoba
//  mac.rs
//
//  Created by Ngonidzashe Mangudya on 26/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! The Trash of a Mac.

use std::{io, path::Path};

use objc2::rc::autoreleasepool;
use objc2_foundation::{NSFileManager, NSURL};

use super::There;

/// Puts a file in the Trash, or in the one of the disk it is on.
pub(super) fn throw(path: &Path, _: i64) -> io::Result<There> {
    autoreleasepool(|_| {
        let own = NSURL::from_file_path(path).ok_or(io::ErrorKind::InvalidFilename)?;
        let mut there = None;
        NSFileManager::defaultManager()
            .trashItemAtURL_resultingItemURL_error(&own, Some(&mut there))
            .map_err(|error| {
                // The reason alone doesn't say the file's name again.
                let reason = error.localizedFailureReason();
                let reason = reason.unwrap_or_else(|| error.localizedDescription());
                io::Error::other(reason.to_string())
            })?;
        let at = there
            .and_then(|there| there.to_file_path())
            .ok_or_else(|| io::Error::other("it is in the Trash, but nobody knows where"))?;
        Ok(There::File { at, note: None })
    })
}
