//
//  Zoba
//  linux.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Where Zoba keeps things on Linux: where the XDG folders of the person using
//! it are.

use std::{
    env,
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
};

use super::Places;
use crate::Trash;

pub(super) const BACKED_UP: &str = "Backed up";

/// The places when nobody has said anything about folders.
pub(super) fn in_home(home: &Path) -> Places {
    let data = home.join(".local/share");
    let trash = Trash::Folder(data.join("Trash"));
    let (cache, documents) = (home.join(".cache"), home.join("Documents"));
    places(&data, &cache, &documents, trash)
}

/// Where programs keep what is this user's.
pub(crate) fn data_of_user() -> Option<PathBuf> {
    let own = whole(env::var_os("XDG_DATA_HOME"));
    own.or_else(|| Some(env::home_dir()?.join(".local/share")))
}

pub(super) fn of_user() -> Option<Places> {
    let home = env::home_dir()?;
    let data = data_of_user()?;
    let cache = whole(env::var_os("XDG_CACHE_HOME")).unwrap_or_else(|| home.join(".cache"));
    let settings = whole(env::var_os("XDG_CONFIG_HOME")).unwrap_or_else(|| home.join(".config"));
    let said = fs::read_to_string(settings.join("user-dirs.dirs")).unwrap_or_default();
    let documents = documents(&said, &home).unwrap_or_else(|| home.join("Documents"));
    Some(places(&data, &cache, &documents, Trash::System))
}

fn places(data: &Path, cache: &Path, documents: &Path, trash: Trash) -> Places {
    let data = data.join("zoba");
    Places {
        backups: Some(data.join("Backups")),
        data,
        cache: cache.join("zoba"),
        designs: documents.join("Zoba"),
        trash,
    }
}

/// A folder that a variable names. One that isn't a whole path doesn't count.
fn whole(own: Option<OsString>) -> Option<PathBuf> {
    own.map(PathBuf::from).filter(|own| own.is_absolute())
}

/// The folder for documents, which has another name in every language. The
/// desktop writes it down as `XDG_DOCUMENTS_DIR="$HOME/Documents"`.
fn documents(said: &str, home: &Path) -> Option<PathBuf> {
    let mut lines = said.lines().map(str::trim);
    let own = lines.find_map(|line| line.strip_prefix("XDG_DOCUMENTS_DIR="))?;
    let own = own.trim().trim_matches('"');
    let own = match own.strip_prefix("$HOME") {
        Some(rest) => home.join(rest.trim_start_matches('/')),
        None => PathBuf::from(own),
    };
    // Whoever has no such folder has their home there.
    (own.is_absolute() && own != home).then_some(own)
}

#[cfg(test)]
#[path = "linux_tests.rs"]
mod tests;
