//
//  Zoba
//  when.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! When something was, in as few words as it takes.

use jiff::{Timestamp, ZonedDateTime, tz::TimeZone};

/// When something was: `14:31` today, `Yesterday 14:31`, `Monday 14:31` in the
/// last week, and else the day. Both are seconds since 1970.
#[must_use]
pub fn when(at: i64, now: i64, zone: &TimeZone) -> String {
    let (Some(at), Some(now)) = (zoned(at, zone), zoned(now, zone)) else {
        return String::new();
    };
    match days_between(&at, &now) {
        // A clock that was set back doesn't make it tomorrow.
        ..=0 => at.strftime("%H:%M").to_string(),
        1 => at.strftime("Yesterday %H:%M").to_string(),
        2..=6 => at.strftime("%A %H:%M").to_string(),
        _ if at.year() == now.year() => at.strftime("%-d %B").to_string(),
        _ => at.strftime("%-d %B %Y").to_string(),
    }
}

/// The same with the time, where there is room for it.
#[must_use]
pub fn day_and_time(at: i64, now: i64, zone: &TimeZone) -> String {
    let short = when(at, now, zone);
    if short.contains(':') {
        return short;
    }
    match zoned(at, zone) {
        Some(at) => format!("{short}, {}", at.strftime("%H:%M")),
        None => short,
    }
}

/// The day something was on, over what was done then: `Today`, `Yesterday`,
/// `Monday 21 December` in the last week, and else without the weekday.
#[must_use]
pub fn day(at: i64, now: i64, zone: &TimeZone) -> String {
    let (Some(at), Some(now)) = (zoned(at, zone), zoned(now, zone)) else {
        return String::new();
    };
    match days_between(&at, &now) {
        ..=0 => "Today".to_owned(),
        1 => "Yesterday".to_owned(),
        2..=6 => at.strftime("%A %-d %B").to_string(),
        _ if at.year() == now.year() => at.strftime("%-d %B").to_string(),
        _ => at.strftime("%-d %B %Y").to_string(),
    }
}

/// The time of day something was at.
#[must_use]
pub fn time(at: i64, zone: &TimeZone) -> String {
    zoned(at, zone).map_or_default(|at| at.strftime("%H:%M").to_string())
}

fn days_between(at: &ZonedDateTime, now: &ZonedDateTime) -> i64 {
    let span = at.date().until(now.date());
    span.map_or(0, |span| i64::from(span.get_days()))
}

fn zoned(at: i64, zone: &TimeZone) -> Option<ZonedDateTime> {
    let at = Timestamp::from_second(at).ok()?;
    Some(at.to_zoned_datetime(zone.clone()))
}

#[cfg(test)]
#[path = "when_tests.rs"]
mod tests;
