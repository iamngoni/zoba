//
//  Zoba
//  tidy.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Keeps a design's folder small.
//!
//! Every change is kept for 30 days. After that one version a day stays, for
//! a year. Versions that were given a name stay for good.
//!
//! This runs before a design is opened, when nothing else uses its folder.

use std::{collections::HashSet, fs, io, path::Path};

use crate::{
    past::{Past, has_started, text_of},
    shelf::{pack, pictures_in, sweep, write_whole},
    who::day,
};

const A_DAY: i64 = 86_400_000;
const EVERYTHING: i64 = 30 * A_DAY;
const ONE_A_DAY: i64 = 365 * A_DAY;

/// Packs what is finished, and throws away what is too old.
pub(crate) fn tidy(folder: &Path, now: i64) -> io::Result<()> {
    sweep(folder, "")?;
    for entry in fs::read_dir(folder)? {
        let path = entry?.path();
        if path.extension().is_some_and(|ending| ending == "jsonl") && !has_started(&path) {
            fs::remove_file(path)?;
        }
    }
    let past = Past::of(folder)?;
    past.shelf.sweep()?;
    // Without the version that the file was given last, nobody could tell what
    // another program changed since.
    let saved = past.head().and_then(|head| head.marks.saved);
    let saved = saved.map_or(u64::MAX, |mark| mark.revision);
    let mut thrown = false;
    let mut days = HashSet::new();
    for pair in past.parts.windows(2) {
        let [part, next] = pair else {
            continue;
        };
        let age = now - part.at;
        // What follows can only be made from this when it has no version of
        // its own to start from.
        if age < EVERYTHING || next.base.is_none() || next.from > saved {
            if let Some(log) = &part.log {
                pack_log(log)?;
            }
            continue;
        }
        let one_of_its_day = days.insert(day(part.at));
        let base = part
            .base
            .as_ref()
            .filter(|_| age >= ONE_A_DAY || !one_of_its_day);
        for old in part.log.iter().chain(base) {
            fs::remove_file(old)?;
            thrown = true;
        }
    }
    if thrown {
        discard_pictures(&Past::of(folder)?)?;
    }
    Ok(())
}

fn pack_log(log: &Path) -> io::Result<()> {
    if log.extension().is_some_and(|ending| ending == "jsonl") {
        write_whole(&log.with_added_extension("gz"), &pack(&fs::read(log)?)?)?;
        fs::remove_file(log)?;
    }
    Ok(())
}

/// Throws away the pictures that no version has any more.
fn discard_pictures(past: &Past) -> io::Result<()> {
    let files = past
        .parts
        .iter()
        .flat_map(|part| part.log.iter().chain(&part.base))
        .chain(past.named.values());
    let mut used: HashSet<String> = HashSet::new();
    for file in files {
        // When one can't be read, nobody knows which pictures it needs.
        let text = text_of(file)?;
        used.extend(pictures_in(&text).map(str::to_owned));
    }
    let unused = past.shelf.names().into_iter();
    for name in unused.filter(|name| !used.contains(name)) {
        past.shelf.discard(&name)?;
    }
    Ok(())
}

#[cfg(test)]
#[path = "tidy_tests.rs"]
mod tests;
