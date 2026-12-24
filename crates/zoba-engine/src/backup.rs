//
//  Zoba
//  backup.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Copies of a design in your iCloud Drive.
//!
//! Each design has a folder there. Copies are packed, and every picture is
//! stored once, so a day of work costs little room and little data. They can
//! be opened without Zoba: a copy is a packed text file, and the pictures are
//! pictures.
//!
//! The last 30 copies stay, and one a day for 90 days.

use std::{
    collections::{BTreeMap, HashSet},
    fs, io,
    path::Path,
};

use jiff::{Unit, civil::Date, tz::TimeZone};
use serde::{Deserialize, Serialize};
use zoba_doc::Document;

use crate::{
    Moment,
    shelf::{Shelf, sweep, write_whole},
    who::{day, moment},
};

const LIST: &str = "backups.json";
const LATEST: usize = 30;
const DAYS: i32 = 90;

/// What was copied so far. It is kept on this Mac, because looking through
/// the copies themselves could mean downloading them all.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Backups {
    /// What the design's folder is called.
    folder: Option<String>,
    /// The version that was copied last.
    pub revision: Option<u64>,
    /// When it was last tried, in milliseconds since 1970.
    pub at: i64,
    /// When the last copy was made.
    #[serde(default)]
    pub made: Option<i64>,
    /// Each copy, and the pictures it shows.
    copies: BTreeMap<String, Vec<String>>,
}

impl Backups {
    /// What a design's folder says about its copies.
    pub fn of(room: &Path) -> Self {
        let list = fs::read(room.join(LIST)).ok();
        list.and_then(|list| serde_json::from_slice(&list).ok())
            .unwrap_or_default()
    }

    /// Makes a copy. Says whether there is anywhere to put it: without
    /// iCloud Drive there isn't.
    pub fn add(
        &mut self,
        root: &Path,
        room: &Path,
        stem: &str,
        design: &Moment,
        now: i64,
    ) -> io::Result<bool> {
        if !root.parent().is_some_and(Path::is_dir) {
            return Ok(false);
        }
        // Nothing counts as done before all of it is.
        let mut next = self.clone();
        let called = next.folder.get_or_insert_with(|| free_name(root, stem));
        let folder = root.join(called);
        fs::create_dir_all(&folder)?;
        let (name, pictures) = copy(&folder, &design.doc, now)?;
        next.copies.insert(name, pictures);
        next.revision = Some(design.revision);
        next.at = now;
        next.made = Some(now);
        next.thin(&folder, day(now));
        fs::create_dir_all(room)?;
        write_whole(&room.join(LIST), &serde_json::to_vec_pretty(&next)?)?;
        *self = next;
        Ok(true)
    }

    /// Throws away the copies there are enough of. One that can't be removed
    /// now does no harm.
    fn thin(&mut self, folder: &Path, today: Date) {
        let names: Vec<String> = self.copies.keys().cloned().collect();
        let date = |name: &str| name.get(..10).and_then(|date| date.parse::<Date>().ok());
        let (older, latest) = names.split_at(names.len().saturating_sub(LATEST));
        let mut days: HashSet<Option<Date>> = latest.iter().map(|name| date(name)).collect();
        for name in older.iter().rev() {
            let date = date(name);
            let recent = date.is_some_and(|date| {
                let age = date.until((Unit::Day, today));
                age.is_ok_and(|age| age.get_days() <= DAYS)
            });
            if !recent || !days.insert(date) {
                self.copies.remove(name);
                let _ = fs::remove_file(folder.join(name));
            }
        }
        let used: HashSet<&String> = self.copies.values().flatten().collect();
        let shelf = Shelf::in_folder(folder);
        let _ = sweep(folder, "").and_then(|()| shelf.sweep());
        for name in shelf.names().iter().filter(|name| !used.contains(name)) {
            let _ = shelf.discard(name);
        }
    }
}

/// A name for a design's folder that nothing has yet.
fn free_name(root: &Path, stem: &str) -> String {
    let mut name = stem.to_owned();
    let mut count = 1;
    while root.join(&name).exists() {
        count += 1;
        name = format!("{stem} {count}");
    }
    name
}

/// Writes a copy, named after the time where this Mac is.
fn copy(folder: &Path, doc: &Document, now: i64) -> io::Result<(String, Vec<String>)> {
    let time = moment(now).to_zoned_datetime(TimeZone::system());
    let stem = time.strftime("%Y-%m-%d %H.%M.%S");
    let mut name = format!("{stem}.zob.gz");
    let mut count = 1;
    while folder.join(&name).exists() {
        count += 1;
        name = format!("{stem} {count}.zob.gz");
    }
    let pictures = Shelf::in_folder(folder).write_version(&folder.join(&name), doc)?;
    Ok((name, pictures))
}

#[cfg(test)]
#[path = "backup_tests.rs"]
mod tests;
