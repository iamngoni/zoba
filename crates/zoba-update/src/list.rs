//
//  Zoba
//  list.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What a release has.
//!
//! Every release comes with `SHA256SUMS`, a line for each file with what its
//! bytes add up to. The names say which version it is. Together with a
//! signature that makes it the one thing a Zoba has to trust.

use std::{collections::BTreeMap, fmt};

#[cfg(any(test, feature = "testing"))]
use sha2::{Digest as _, Sha256};
use thiserror::Error;

use crate::Version;

/// What the bytes of a file add up to, by SHA-256.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Sum(pub(crate) [u8; 32]);

/// Why a list is of no use.
#[derive(Clone, Copy, Debug, Error, PartialEq, Eq)]
pub enum BadList {
    /// It names nothing.
    #[error("it has no files")]
    Empty,
    /// It names files of several versions.
    #[error("it has files of both {0} and {1}")]
    Mixed(Version, Version),
}

/// The files of one release.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct List {
    version: Version,
    /// By what follows the version, such as `macos-arm64.dmg`.
    files: BTreeMap<String, Sum>,
}

impl List {
    /// Reads one. Lines that say something else are left out, so that later
    /// ones may say more than this Zoba understands.
    pub(crate) fn read(text: &str) -> Result<Self, BadList> {
        let mut version = None;
        let mut files = BTreeMap::new();
        for (sum, own, kind) in text.lines().filter_map(line) {
            let first = *version.get_or_insert(own);
            if first != own {
                return Err(BadList::Mixed(first, own));
            }
            files.insert(kind.to_owned(), sum);
        }
        let version = version.ok_or(BadList::Empty)?;
        Ok(Self { version, files })
    }

    pub(crate) const fn version(&self) -> Version {
        self.version
    }

    /// The name of a file and what it adds up to, if there is one of this kind.
    pub(crate) fn file(&self, kind: &str) -> Option<(String, Sum)> {
        let sum = self.files.get(kind)?;
        Some((format!("Zoba-{}-{kind}", self.version), *sum))
    }
}

/// `<sum>  Zoba-<version>-<kind>`, as `shasum` writes it. A star before the
/// name means that every byte counts, which it always does.
fn line(line: &str) -> Option<(Sum, Version, &str)> {
    let (sum, name) = line.split_once(' ')?;
    let name = name.strip_prefix([' ', '*'])?;
    let (version, kind) = name.strip_prefix("Zoba-")?.split_once('-')?;
    Some((Sum::read(sum)?, Version::read(version)?, kind))
}

impl Sum {
    /// What these bytes add up to.
    #[cfg(any(test, feature = "testing"))]
    pub(crate) fn of(bytes: &[u8]) -> Self {
        Self(Sha256::digest(bytes).into())
    }

    fn read(text: &str) -> Option<Self> {
        let mut sum = [0; 32];
        if text.len() != 64 || !text.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return None;
        }
        for (at, byte) in sum.iter_mut().enumerate() {
            *byte = u8::from_str_radix(text.get(at * 2..at * 2 + 2)?, 16).ok()?;
        }
        Some(Self(sum))
    }
}

impl fmt::Display for Sum {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.iter().try_for_each(|byte| write!(f, "{byte:02x}"))
    }
}

#[cfg(test)]
#[path = "list_tests.rs"]
mod tests;
