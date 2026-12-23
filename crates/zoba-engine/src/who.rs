//
//  Zoba
//  who.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Who makes changes, and when.

use std::{
    fmt,
    sync::{
        Arc,
        atomic::{AtomicI64, Ordering},
    },
};

use jiff::{Timestamp, civil::Date, tz::TimeZone};
use serde::{Deserialize, Serialize};

/// Who made a change.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Author {
    /// The person at this Mac.
    User,
    /// An agent.
    Agent {
        /// What it is called, such as "Claude". A second one at the same
        /// time is "Claude 2".
        name: Arc<str>,
        /// The connection it works through. A new one starts a new session.
        session: Arc<str>,
    },
    /// Another program that wrote to the file, such as git.
    Outside,
    /// Zoba itself.
    Zoba,
}

impl Author {
    /// What tells one author from another. Everyone has their own undo.
    #[must_use]
    pub fn key(&self) -> &str {
        match self {
            Self::User => "user",
            Self::Agent { session, .. } => session,
            Self::Outside => "outside",
            Self::Zoba => "zoba",
        }
    }

    /// Whether this is the person at this Mac.
    #[must_use]
    pub const fn is_user(&self) -> bool {
        matches!(self, Self::User)
    }
}

impl fmt::Display for Author {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::User => f.write_str("the user"),
            Self::Agent { name, .. } => f.write_str(name),
            Self::Outside => f.write_str("another program"),
            Self::Zoba => f.write_str("Zoba"),
        }
    }
}

/// Tells the time. Tests move it on by themselves.
#[derive(Clone, Debug, Default)]
pub struct Clock(Option<Arc<AtomicI64>>);

impl Clock {
    /// A clock that stands still at this many seconds since 1970, until it is
    /// told to move.
    #[must_use]
    pub fn stopped_at(second: i64) -> Self {
        Self(Some(Arc::new(AtomicI64::new(second * 1000))))
    }

    /// Moves a stopped clock on. Does nothing to a real one.
    pub fn advance(&self, milliseconds: i64) {
        if let Some(time) = &self.0 {
            time.fetch_add(milliseconds, Ordering::SeqCst);
        }
    }

    /// Whether it only moves when it is told to.
    #[must_use]
    pub const fn is_stopped(&self) -> bool {
        self.0.is_some()
    }

    /// Milliseconds since 1970.
    #[must_use]
    pub fn now(&self) -> i64 {
        self.0.as_ref().map_or_else(
            || Timestamp::now().as_millisecond(),
            |time| time.load(Ordering::SeqCst),
        )
    }
}

/// The day a moment was on, where this Mac is.
pub(crate) fn day(at: i64) -> Date {
    moment(at).to_zoned_datetime(TimeZone::system()).date()
}

/// A moment as people read it, down to the second.
pub(crate) fn moment(at: i64) -> Timestamp {
    Timestamp::from_millisecond(at).unwrap_or_default()
}

#[cfg(test)]
#[path = "who_tests.rs"]
mod tests;
