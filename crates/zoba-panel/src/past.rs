//
//  Zoba
//  past.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! The list of everything that was done to a design.

use std::{ops::RangeInclusive, sync::Arc};

use jiff::tz::TimeZone;
use zoba_engine::{Author, Turn, Version};
use zoba_hand::YOU;

use crate::when::{day, day_and_time};

/// Something that was done to a design: a change, or a few that somebody made
/// in one go, such as the letters of a word.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    /// The versions it made.
    pub versions: RangeInclusive<u64>,
    /// When it was done, in seconds since 1970.
    pub at: i64,
    /// Who did it. Nobody knows that of the first version there is, or of
    /// days that are long gone.
    pub by: Option<Author>,
    /// What it did, in a few words.
    pub what: Arc<str>,
    /// What the version is called that it led to.
    pub name: Option<Arc<str>>,
}

impl Step {
    fn new(version: &Version, is_first: bool) -> Self {
        let revision = version.revision;
        let note = version.note.as_ref();
        let unknown = if is_first {
            "How it was at first"
        } else {
            "How it was that day"
        };
        Self {
            versions: revision..=revision,
            at: version.at.div_euclid(1000),
            by: note.map(|note| note.by.clone()),
            what: note.map_or_else(|| unknown.into(), zoba_engine::Note::says),
            name: version.name.clone(),
        }
    }

    /// The version it led to.
    #[must_use]
    pub const fn version(&self) -> u64 {
        *self.versions.end()
    }

    /// What it is called in the list.
    #[must_use]
    pub fn title(&self) -> &Arc<str> {
        self.name.as_ref().unwrap_or(&self.what)
    }

    /// Who did it.
    #[must_use]
    pub fn who(&self) -> Option<String> {
        self.by.as_ref().map(|by| match by {
            Author::User => YOU.to_owned(),
            Author::Outside => "Another program".to_owned(),
            Author::Agent { .. } | Author::Zoba => by.to_string(),
        })
    }

    /// Everything about it that its title doesn't say.
    #[must_use]
    pub fn about(&self, now: i64, zone: &TimeZone) -> String {
        let mut parts = Vec::new();
        match (&self.name, self.who()) {
            (Some(_), Some(who)) => parts.push(format!("{who}: {}", self.what)),
            (Some(_), None) => parts.push(self.what.to_string()),
            (None, Some(who)) => parts.push(who),
            (None, None) => {}
        }
        parts.push(day_and_time(self.at, now, zone));
        parts.push(format!("version {}", self.version()));
        parts.join(", ")
    }
}

/// Everything that was done, the latest first, as the versions are.
/// `is_whole` says whether these are all the versions there are.
#[must_use]
pub fn steps(versions: &[Version], is_whole: bool) -> Vec<Step> {
    let mut steps: Vec<Step> = Vec::with_capacity(versions.len());
    // Whether the last one is more of what comes next, which is older.
    let mut goes_on = false;
    for (at, version) in versions.iter().enumerate() {
        let by = version.note.as_ref().map(|note| &note.by);
        if goes_on
            && version.name.is_none()
            && let Some(last) = steps.last_mut()
            && last.by.as_ref() == by
            && *last.versions.start() == version.revision + 1
        {
            last.versions = version.revision..=*last.versions.end();
        } else {
            let is_first = is_whole && at + 1 == versions.len();
            steps.push(Step::new(version, is_first));
        }
        goes_on = version
            .note
            .as_ref()
            .is_some_and(|note| note.turn == Turn::More);
    }
    steps
}

/// A line of the list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Line {
    /// What was done from here on was done on this day.
    Day(String),
    /// One of the steps, by its place among those that are listed.
    Step(usize),
}

/// The lines for these steps, with a heading over every day.
pub fn lines<'a>(
    steps: impl IntoIterator<Item = &'a Step>,
    now: i64,
    zone: &TimeZone,
) -> Vec<Line> {
    let mut lines = Vec::new();
    let mut last = String::new();
    for (at, step) in steps.into_iter().enumerate() {
        let day = day(step.at, now, zone);
        if day != last {
            lines.push(Line::Day(day.clone()));
            last = day;
        }
        lines.push(Line::Step(at));
    }
    lines
}

#[cfg(test)]
#[path = "past_tests.rs"]
mod tests;
