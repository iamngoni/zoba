//
//  Zoba
//  error.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Why an edit can't be made, in words the person or agent who asked for it
//! can act on.

use std::fmt;

use zoba_file::Expected;

/// What sort of thing went wrong.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Why {
    /// Something it names isn't there.
    NotFound,
    /// A name fits several things.
    Unclear,
    /// A value doesn't fit its key.
    Value,
    /// Something can't go where it was put.
    Place,
    /// Something would contain itself.
    Loop,
    /// Other layers still use it.
    InUse,
    /// The name is already taken.
    Taken,
}

/// Why an edit can't be made.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditError {
    /// What sort of thing went wrong.
    pub why: Why,
    /// What went wrong, and what to do about it.
    pub what: String,
}

impl EditError {
    /// Says that something can't be done, and what to do about it.
    pub fn new(why: Why, what: impl Into<String>) -> Self {
        Self {
            why,
            what: what.into(),
        }
    }

    pub(crate) fn not_found(what: impl Into<String>) -> Self {
        Self::new(Why::NotFound, what)
    }

    /// Says which layer an error is about.
    pub(crate) fn on(mut self, layer: &str) -> Self {
        self.what = format!("{layer}: {}", self.what);
        self
    }
}

impl std::error::Error for EditError {}

impl fmt::Display for EditError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.what)
    }
}

impl From<Expected> for EditError {
    fn from(error: Expected) -> Self {
        Self::new(Why::Value, error.to_string())
    }
}
