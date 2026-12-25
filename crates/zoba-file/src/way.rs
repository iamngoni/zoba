//
//  Zoba
//  way.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! The way from one file to another.
//!
//! A design names the files it uses by the way from its own folder, so that
//! both can move together.

use std::path::{Component, Path, PathBuf};

/// The way from a folder to a file, both given from the root of the disk.
#[must_use]
pub fn relative(folder: &Path, file: &Path) -> String {
    let parts = |path: &Path| -> Vec<String> {
        path.components()
            .filter(|part| !matches!(part, Component::CurDir))
            .map(|part| part.as_os_str().to_string_lossy().to_string())
            .collect()
    };
    let (from, to) = (parts(folder), parts(file));
    let same = from.iter().zip(&to);
    let same = same.take_while(|(one, other)| is_same(one, other)).count();
    // Only the disk itself is the same, or not even that.
    let disk = folder.components();
    let disk = disk.take_while(|part| !matches!(part, Component::Normal(_)));
    if same <= disk.count().max(1) {
        return file.display().to_string();
    }
    let up = std::iter::repeat_n("..", from.len() - same);
    let down = to[same..].iter().map(String::as_str);
    up.chain(down).collect::<Vec<_>>().join("/")
}

/// Whether two names in a path are the same. Windows doesn't care how they
/// are written.
fn is_same(one: &str, other: &str) -> bool {
    one == other || cfg!(windows) && one.to_lowercase() == other.to_lowercase()
}

/// Where a way from a folder leads.
#[must_use]
pub fn absolute(folder: &Path, way: &str) -> PathBuf {
    let mut at = PathBuf::new();
    for part in folder.join(way).components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => {
                at.pop();
            }
            part => at.push(part),
        }
    }
    at
}

#[cfg(test)]
#[path = "way_tests.rs"]
mod tests;
