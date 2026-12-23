//
//  Zoba
//  id.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Names for things in a file: layers, pages, assets, variables, and the
//! paths that reach a part inside a component someone has used.

use std::{fmt, str::FromStr, sync::Arc};

use sha2::{Digest, Sha256};
use smallvec::SmallVec;
use thiserror::Error;

/// A variable, axis, library or property name.
pub type Name = Arc<str>;

/// Why a piece of text isn't an identifier.
#[derive(Debug, Error, PartialEq, Eq)]
#[error("`{0}` isn't an ID. IDs are 8 letters and digits")]
pub struct NotAnId(pub String);

/// A layer, page or comment: 8 letters and digits, unique in its file.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Id([u8; 8]);

impl Id {
    const LETTERS: &[u8; 36] = b"abcdefghijklmnopqrstuvwxyz0123456789";

    /// The text of the ID.
    #[must_use]
    pub fn as_str(&self) -> &str {
        // Only ASCII letters and digits ever get in.
        std::str::from_utf8(&self.0).unwrap_or_default()
    }

    /// An ID worked out from `text`, always the same for the same text.
    ///
    /// Imports use it so bringing a file in twice names its layers the same.
    #[must_use]
    pub fn from_hash(text: &str) -> Self {
        let digest = Sha256::digest(text.as_bytes());
        let mut id = [0; 8];
        for (letter, byte) in id.iter_mut().zip(digest) {
            *letter = Self::LETTERS[usize::from(byte) % Self::LETTERS.len()];
        }
        Self(id)
    }
}

impl FromStr for Id {
    type Err = NotAnId;

    fn from_str(text: &str) -> Result<Self, NotAnId> {
        let bytes: [u8; 8] = text
            .as_bytes()
            .try_into()
            .map_err(|_| NotAnId(text.to_owned()))?;
        if bytes.iter().all(u8::is_ascii_alphanumeric) {
            Ok(Self(bytes))
        } else {
            Err(NotAnId(text.to_owned()))
        }
    }
}

impl fmt::Display for Id {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl fmt::Debug for Id {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Makes new IDs.
#[derive(Debug, Clone)]
pub struct IdMaker(fastrand::Rng);

impl Default for IdMaker {
    fn default() -> Self {
        Self(fastrand::Rng::new())
    }
}

impl IdMaker {
    /// A maker that gives the same IDs every time, for tests.
    #[must_use]
    pub fn seeded(seed: u64) -> Self {
        Self(fastrand::Rng::with_seed(seed))
    }

    /// A new ID that `taken` doesn't know.
    pub fn next(&mut self, taken: impl Fn(Id) -> bool) -> Id {
        loop {
            let mut id = [0; 8];
            for letter in &mut id {
                *letter = Id::LETTERS[self.0.usize(..Id::LETTERS.len())];
            }
            let id = Id(id);
            if !taken(id) {
                return id;
            }
        }
    }
}

/// The way to a layer: its own ID, or the ID of a use, then the ID of a part
/// inside that component, and so on inwards.
#[derive(Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Path(SmallVec<[Id; 2]>);

impl Path {
    /// The path to a part, one step further in.
    #[must_use]
    pub fn join(&self, part: Id) -> Self {
        let mut steps = self.0.clone();
        steps.push(part);
        Self(steps)
    }

    /// This path followed by all the steps of `inner`.
    #[must_use]
    pub fn join_all(&self, inner: &Self) -> Self {
        let mut steps = self.0.clone();
        steps.extend_from_slice(&inner.0);
        Self(steps)
    }

    /// The layer in the file the path starts from.
    #[must_use]
    pub fn first(&self) -> Id {
        self.0[0]
    }

    /// The part the path ends at.
    #[must_use]
    pub fn last(&self) -> Id {
        self.0[self.0.len() - 1]
    }

    /// Every step, from the outside in.
    #[must_use]
    pub fn steps(&self) -> &[Id] {
        &self.0
    }

    /// The ID, when the path is a layer in the file and not a part of a use.
    #[must_use]
    pub fn as_id(&self) -> Option<Id> {
        match self.0.as_slice() {
            [id] => Some(*id),
            _ => None,
        }
    }

    /// The path without its first step, when anything is left.
    #[must_use]
    pub fn inner(&self) -> Option<Self> {
        (self.0.len() > 1).then(|| Self(SmallVec::from_slice(&self.0[1..])))
    }

    /// The path without its last step, when anything is left.
    #[must_use]
    pub fn outer(&self) -> Option<Self> {
        (self.0.len() > 1).then(|| Self(SmallVec::from_slice(&self.0[..self.0.len() - 1])))
    }

    /// Whether `self` begins with all the steps of `start`.
    #[must_use]
    pub fn starts_with(&self, start: &Self) -> bool {
        self.0.starts_with(&start.0)
    }
}

impl From<Id> for Path {
    fn from(id: Id) -> Self {
        Self(SmallVec::from_slice(&[id]))
    }
}

impl FromStr for Path {
    type Err = NotAnId;

    fn from_str(text: &str) -> Result<Self, NotAnId> {
        text.split('/')
            .map(Id::from_str)
            .collect::<Result<_, _>>()
            .map(Self)
    }
}

impl fmt::Display for Path {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (index, id) in self.0.iter().enumerate() {
            if index > 0 {
                f.write_str("/")?;
            }
            f.write_str(id.as_str())?;
        }
        Ok(())
    }
}

impl fmt::Debug for Path {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

/// A component, in this file or in one of its libraries.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Ref {
    /// The library's name, when it isn't this file.
    pub library: Option<Name>,
    /// The component.
    pub id: Id,
}

impl From<Id> for Ref {
    fn from(id: Id) -> Self {
        Self { library: None, id }
    }
}

impl FromStr for Ref {
    type Err = NotAnId;

    fn from_str(text: &str) -> Result<Self, NotAnId> {
        match text.rsplit_once(':') {
            Some((library, id)) if !library.is_empty() => Ok(Self {
                library: Some(library.into()),
                id: id.parse().map_err(|_| NotAnId(text.to_owned()))?,
            }),
            _ => Ok(Self::from(text.parse::<Id>()?)),
        }
    }
}

impl fmt::Display for Ref {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(library) = &self.library {
            write!(f, "{library}:")?;
        }
        f.write_str(self.id.as_str())
    }
}

/// A picture, script or shader kept in the file: a readable name and the
/// start of its content's SHA-256, so the same content is only kept once.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct AssetId(Arc<str>);

impl AssetId {
    /// Names an asset after its content.
    #[must_use]
    pub fn for_content(name: &str, content: &[u8]) -> Self {
        let mut slug = String::new();
        let stem = name.rsplit_once('.').map_or(name, |(stem, _)| stem);
        for letter in stem.chars() {
            if letter.is_ascii_alphanumeric() {
                slug.push(letter.to_ascii_lowercase());
            } else if !slug.is_empty() && !slug.ends_with('-') {
                slug.push('-');
            }
            if slug.len() >= 40 {
                break;
            }
        }
        let slug = slug.trim_end_matches('-');
        let slug = if slug.is_empty() { "asset" } else { slug };
        let digest = Sha256::digest(content);
        Self(format!("{slug}-{:02x}{:02x}{:02x}", digest[0], digest[1], digest[2]).into())
    }

    /// The same ID with a number behind it, for when it is taken.
    pub(crate) fn numbered(&self, number: usize) -> Self {
        Self(format!("{self}-{number}").into())
    }

    /// The text of the ID.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The part that was made from a name, for naming what it becomes.
    #[must_use]
    pub fn name(&self) -> &str {
        let is_digest = |part: &str| part.len() == 6 && part.bytes().all(|b| b.is_ascii_hexdigit());
        let mut name = self.as_str();
        // Behind the digest there can be a number.
        while let Some((start, end)) = name.rsplit_once('-') {
            if is_digest(end) {
                return start;
            }
            if !end.bytes().all(|b| b.is_ascii_digit()) {
                break;
            }
            name = start;
        }
        self.as_str()
    }
}

impl FromStr for AssetId {
    type Err = NotAnId;

    fn from_str(text: &str) -> Result<Self, NotAnId> {
        let fits = !text.is_empty()
            && text.len() <= 80
            && text
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
        if fits {
            Ok(Self(text.into()))
        } else {
            Err(NotAnId(text.to_owned()))
        }
    }
}

impl fmt::Display for AssetId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[cfg(test)]
#[path = "id_tests.rs"]
mod tests;
