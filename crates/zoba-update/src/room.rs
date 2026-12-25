//
//  Zoba
//  room.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! The folder where a new version is unpacked.

use std::{
    fs::{self, File},
    io,
    path::{Path, PathBuf},
};

use sha2::{Digest as _, Sha256};

use crate::list::Sum;

/// Everything in a folder that isn't a folder itself, each by its way from
/// there, always in the same order.
pub(crate) fn files(folder: &Path) -> io::Result<Vec<PathBuf>> {
    let mut all = Vec::new();
    let mut folders = vec![PathBuf::new()];
    while let Some(own) = folders.pop() {
        for entry in fs::read_dir(folder.join(&own))? {
            let entry = entry?;
            let way = own.join(entry.file_name());
            if entry.file_type()?.is_dir() {
                folders.push(way);
            } else {
                all.push(way);
            }
        }
    }
    all.sort();
    Ok(all)
}

/// What everything in a folder adds up to, with the names.
pub(crate) fn whole(folder: &Path) -> io::Result<Sum> {
    let mut sum = Sha256::new();
    for way in files(folder)? {
        let path = folder.join(&way);
        let name = way.as_os_str().as_encoded_bytes();
        sum.update((name.len() as u64).to_le_bytes());
        sum.update(name);
        let own = fs::symlink_metadata(&path)?;
        if own.is_symlink() {
            sum.update(b"link");
            sum.update(fs::read_link(&path)?.as_os_str().as_encoded_bytes());
        } else {
            sum.update(own.len().to_le_bytes());
            io::copy(&mut File::open(&path)?, &mut Into(&mut sum))?;
        }
    }
    Ok(Sum(sum.finalize().into()))
}

/// Adds whatever is written to a sum.
struct Into<'a>(&'a mut Sha256);

impl io::Write for Into<'_> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.update(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[cfg(test)]
#[path = "room_tests.rs"]
mod tests;
