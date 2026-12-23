//
//  Zoba
//  named.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Versions that were given a name, which are kept for good.

use std::{fs, io, path::Path, sync::Arc};

use serde::{Deserialize, Serialize};
use zoba_doc::Document;

use crate::{
    Author,
    log::part_path,
    past::NAMED,
    shelf::{Shelf, write_whole},
};

const LIST: &str = "names.json";

/// A version with a name.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Named {
    /// Which version it is.
    pub revision: u64,
    /// When it was named, in milliseconds since 1970.
    pub at: i64,
    /// Its name.
    pub name: Arc<str>,
    /// Who named it.
    pub by: Author,
}

/// The versions in a design's folder that have names, oldest first.
pub(crate) fn all(folder: &Path) -> Vec<Named> {
    let list = fs::read(folder.join(LIST)).ok();
    list.and_then(|list| serde_json::from_slice(&list).ok())
        .unwrap_or_default()
}

fn write(folder: &Path, all: &[Named]) -> io::Result<()> {
    write_whole(&folder.join(LIST), &serde_json::to_vec_pretty(all)?)
}

/// Keeps a version under a name. One that has a name already gets this one.
pub(crate) fn add(folder: &Path, doc: &Document, new: Named) -> io::Result<()> {
    let mut all = all(folder);
    if let Some(old) = all.iter_mut().find(|old| old.revision == new.revision) {
        *old = new;
    } else {
        let path = part_path(folder, new.revision, new.at, NAMED);
        fs::create_dir_all(folder)?;
        Shelf::in_folder(folder).write_version(&path, doc)?;
        all.push(new);
        all.sort_by_key(|named| named.revision);
    }
    write(folder, &all)
}

/// Takes a version's name away again. Says whether it had one.
pub(crate) fn remove(folder: &Path, revision: u64) -> io::Result<bool> {
    let mut all = all(folder);
    let Some(at) = all.iter().position(|named| named.revision == revision) else {
        return Ok(false);
    };
    let old = all.remove(at);
    write(folder, &all)?;
    let path = part_path(folder, old.revision, old.at, NAMED);
    // Without its name in the list, the file is of no use.
    let _ = fs::remove_file(path);
    Ok(true)
}

#[cfg(test)]
#[path = "named_tests.rs"]
mod tests;
