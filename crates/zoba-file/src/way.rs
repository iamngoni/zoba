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
    let same = from.iter().zip(&to).take_while(|(one, other)| one == other);
    let same = same.count();
    // Only the disk itself is the same.
    if same <= 1 {
        return file.display().to_string();
    }
    let up = std::iter::repeat_n("..", from.len() - same);
    let down = to[same..].iter().map(String::as_str);
    up.chain(down).collect::<Vec<_>>().join("/")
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
