//
//  Zoba
//  files.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Files that were made: what they are called, and how they are written.

use std::{
    collections::HashSet,
    fs, io,
    path::{Path as FilePath, PathBuf},
    sync::{
        Mutex, PoisonError,
        atomic::{AtomicUsize, Ordering},
    },
};

use thiserror::Error;
use zoba_file::Path;
use zoba_view::View;

use crate::names::Case;

/// How many files are made side by side.
const WORKERS: usize = 6;

/// A file that only has to be written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Made {
    /// Where it goes.
    pub path: PathBuf,
    /// What is in it.
    pub data: Vec<u8>,
    /// What it shows.
    pub what: String,
}

/// A file that couldn't be written.
#[derive(Debug, Error)]
#[error("{} can't be written: {why}", path.display())]
pub struct NotWritten {
    /// Which.
    pub path: PathBuf,
    /// Why.
    pub why: io::Error,
}

/// Writes files, and the folders they are in.
///
/// # Errors
///
/// With the first one that can't be written.
pub fn write(files: &[Made]) -> Result<(), NotWritten> {
    files.iter().try_for_each(|file| {
        put(&file.path, &file.data).map_err(|why| NotWritten {
            path: file.path.clone(),
            why,
        })
    })
}

fn put(path: &FilePath, data: &[u8]) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    fs::write(path, data)
}

/// How big a file is, for people.
#[must_use]
pub fn weight(bytes: usize) -> String {
    #[expect(clippy::cast_precision_loss, reason = "it is rounded anyway")]
    let kilobytes = bytes as f64 / 1000.0;
    if kilobytes < 1.0 {
        format!("{bytes} bytes")
    } else if kilobytes < 1000.0 {
        format!("{kilobytes:.0} KB")
    } else {
        format!("{:.1} MB", kilobytes / 1000.0)
    }
}

/// What people call a layer.
pub(crate) fn title(view: &View, layer: &Path) -> String {
    let doc = view.doc();
    let own = layer.as_id().and_then(|id| doc.layer(id));
    if let Some(title) = own.and_then(|own| doc.title(own)) {
        return title.to_string();
    }
    let laid = view.holder(layer);
    let placed = laid.as_ref().and_then(|laid| laid.find(layer));
    placed.map_or_else(
        || layer.last().to_string(),
        |placed| placed.node.name.to_string(),
    )
}

/// A name that every system takes, and that no other file here has.
pub(crate) fn file_name(title: &str, taken: &mut HashSet<String>) -> String {
    let clean: String = title
        .chars()
        .map(|letter| match letter {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '-',
            letter if letter.is_control() => ' ',
            letter => letter,
        })
        .take(80)
        .collect();
    let clean = clean.split_whitespace().collect::<Vec<_>>().join(" ");
    let clean = clean.trim_matches(['.', ' ']);
    let clean = if clean.is_empty() { "Layer" } else { clean };
    let mut name = clean.to_owned();
    let mut number = 2;
    // Most disks take "Home" and "home" for the same file.
    while !taken.insert(name.to_lowercase()) {
        name = format!("{clean} {number}");
        number += 1;
    }
    name
}

/// The name of a page, as it is good to have in an address.
pub(crate) fn page_name(title: &str, taken: &mut HashSet<String>) -> String {
    let own: String = Case::Kebab.of(title).chars().take(60).collect();
    let own = own.trim_matches('-');
    let own = if own.is_empty() { "page" } else { own };
    let mut name = own.to_owned();
    let mut number = 2;
    while !taken.insert(name.clone()) {
        name = format!("{own}-{number}");
        number += 1;
    }
    name
}

/// Does jobs on several threads, and gives what came of them in order, or the
/// first thing that went wrong.
pub(crate) fn side_by_side<J: Sync, T: Send, E: Send>(
    jobs: &[J],
    work: impl Fn(&J) -> Result<T, E> + Sync,
) -> Result<Vec<T>, E> {
    let next = AtomicUsize::new(0);
    let done: Mutex<Vec<(usize, Result<T, E>)>> = Mutex::default();
    std::thread::scope(|scope| {
        for _ in 0..WORKERS.min(jobs.len()) {
            scope.spawn(|| {
                loop {
                    let at = next.fetch_add(1, Ordering::Relaxed);
                    let Some(job) = jobs.get(at) else { break };
                    let made = work(job);
                    if made.is_err() {
                        // There is no use in the rest.
                        next.store(jobs.len(), Ordering::Relaxed);
                    }
                    let mut done = done.lock().unwrap_or_else(PoisonError::into_inner);
                    done.push((at, made));
                }
            });
        }
    });
    let mut done = done.into_inner().unwrap_or_else(PoisonError::into_inner);
    done.sort_by_key(|(at, _)| *at);
    done.into_iter().map(|(_, made)| made).collect()
}

#[cfg(test)]
#[path = "files_tests.rs"]
mod tests;
