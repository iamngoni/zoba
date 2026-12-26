//
//  Zoba
//  rooms.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! The folder each design's history is in.
//!
//! A folder is named after the design's ID and where its file is, so a copy
//! of a file gets a history of its own. A file that was moved keeps its
//! history: the folder still says where the file was, and nothing is there
//! any more.

use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::Arc,
};

use serde::{Deserialize, Serialize};
use zoba_file::Id;

use crate::{
    disk::patiently,
    shelf::{digest, write_whole},
};

const KNOWN: &str = "design.json";

/// A design Zoba has had open.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Known {
    /// Where its file is.
    pub path: PathBuf,
    /// Its name.
    pub name: Arc<str>,
    /// When it was last opened, in milliseconds since 1970.
    pub opened: i64,
    /// Whether somebody didn't want to see it among the others any more.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub is_left_out: bool,
}

/// What a design's folder is called.
fn called(id: Id, path: &Path) -> String {
    format!("{id}-{}", &digest(path.as_os_str().as_encoded_bytes())[..8])
}

/// What a design's folder says about it.
fn known(room: &Path) -> Option<Known> {
    serde_json::from_slice(&fs::read(room.join(KNOWN)).ok()?).ok()
}

fn is_gone(path: &Path) -> bool {
    matches!(fs::metadata(path), Err(error) if error.kind() == io::ErrorKind::NotFound)
}

fn rooms(history: &Path) -> Vec<PathBuf> {
    let all = fs::read_dir(history).into_iter().flatten().flatten();
    all.map(|entry| entry.path()).collect()
}

/// The folder for a design. It is made with the first thing that is put in
/// it.
pub(crate) fn room(history: &Path, id: Id, path: &Path) -> PathBuf {
    let own = history.join(called(id, path));
    if own.is_dir() {
        return own;
    }
    let start = format!("{id}-");
    let moved = rooms(history)
        .into_iter()
        .filter(|room| {
            let name = room.file_name().unwrap_or_default();
            name.as_encoded_bytes().starts_with(start.as_bytes())
        })
        .filter_map(|room| Some((known(&room)?, room)))
        .filter(|(known, _)| is_gone(&known.path))
        .max_by_key(|(known, _)| known.opened);
    match moved {
        // When it can't get its new name now, it can the next time.
        Some((_, room)) if patiently(|| fs::rename(&room, &own)).is_err() => room,
        _ => own,
    }
}

/// Gives a design's folder the name that goes with where its file is now.
pub(crate) fn rename(room: &Path, id: Id, path: &Path) -> io::Result<PathBuf> {
    let own = room.with_file_name(called(id, path));
    if own == room || !room.exists() {
        return Ok(own);
    }
    if own.exists() {
        // The history of a file that was here before, with the same ID.
        let aside = format!("before-{:08x}", fastrand::u32(..));
        let aside = own.with_added_extension(aside);
        patiently(|| fs::rename(&own, &aside))?;
    }
    patiently(|| fs::rename(room, &own))?;
    Ok(own)
}

/// Writes in a design's folder which design it is for.
pub(crate) fn remember(room: &Path, design: &Known) -> io::Result<()> {
    fs::create_dir_all(room)?;
    write_whole(&room.join(KNOWN), &serde_json::to_vec_pretty(design)?)
}

/// Notes where a design is by now, and what it is called. That doesn't count as
/// opening it.
pub(crate) fn follow(room: &Path, path: &Path, name: &Arc<str>, now: i64) -> io::Result<()> {
    let before = known(room);
    let is_same = |known: &Known| known.path == path && known.name == *name;
    if before.as_ref().is_some_and(is_same) {
        return Ok(());
    }
    let design = Known {
        path: path.to_owned(),
        name: Arc::clone(name),
        opened: before.as_ref().map_or(now, |known| known.opened),
        is_left_out: before.is_some_and(|known| known.is_left_out),
    };
    remember(room, &design)
}

/// Leaves a design out of the recent ones, or has it there again.
pub(crate) fn leave_out(history: &Path, path: &Path, is_left_out: bool) -> io::Result<()> {
    for room in rooms(history) {
        let own = known(&room).filter(|known| known.path == path);
        if let Some(known) = own.filter(|known| known.is_left_out != is_left_out) {
            let design = Known {
                is_left_out,
                ..known
            };
            remember(&room, &design)?;
        }
    }
    Ok(())
}

/// The designs Zoba has had open and that are still there, the latest first.
pub(crate) fn recent(history: &Path) -> Vec<Known> {
    let mut all: Vec<Known> = rooms(history)
        .iter()
        .filter_map(|room| known(room))
        .filter(|known| !known.is_left_out && known.path.is_file())
        .collect();
    all.sort_by_key(|known| std::cmp::Reverse(known.opened));
    // A file can have two folders after others were moved around it.
    let mut seen = std::collections::HashSet::new();
    all.retain(|known| seen.insert(known.path.clone()));
    all
}

#[cfg(test)]
#[path = "rooms_tests.rs"]
mod tests;
