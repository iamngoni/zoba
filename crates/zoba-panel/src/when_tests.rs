//
//  Zoba
//  when_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use jiff::tz::Offset;

use super::*;

/// Harare, which is two hours ahead all year.
fn harare() -> TimeZone {
    TimeZone::fixed(Offset::constant(2))
}

fn at(time: &str) -> i64 {
    let time: jiff::civil::DateTime = time.parse().unwrap();
    let time = time.to_zoned_datetime(harare()).unwrap();
    time.timestamp().as_second()
}

#[test]
fn what_was_long_ago_is_said_in_other_words() {
    let now = at("2026-12-24T14:31:00");
    for (time, short, long) in [
        ("2026-12-24T14:30:59", "14:30", "14:30"),
        ("2026-12-24T00:05:00", "00:05", "00:05"),
        ("2026-12-23T23:59:00", "Yesterday 23:59", "Yesterday 23:59"),
        ("2026-12-21T09:00:00", "Monday 09:00", "Monday 09:00"),
        ("2026-12-02T09:00:00", "2 December", "2 December, 09:00"),
        (
            "2025-12-24T09:00:00",
            "24 December 2025",
            "24 December 2025, 09:00",
        ),
        // Somebody set the clock back.
        ("2026-12-25T08:00:00", "08:00", "08:00"),
    ] {
        assert_eq!(when(at(time), now, &harare()), short);
        assert_eq!(day_and_time(at(time), now, &harare()), long);
    }
}

#[test]
fn what_was_done_on_a_day_has_that_over_it() {
    let now = at("2026-12-24T14:31:00");
    for (time, words) in [
        ("2026-12-24T00:05:00", "Today"),
        ("2026-12-23T23:59:00", "Yesterday"),
        ("2026-12-22T09:00:00", "Tuesday 22 December"),
        ("2026-12-18T09:00:00", "Friday 18 December"),
        ("2026-12-17T09:00:00", "17 December"),
        ("2026-01-02T09:00:00", "2 January"),
        ("2025-12-24T09:00:00", "24 December 2025"),
        ("2026-12-25T08:00:00", "Today"),
    ] {
        assert_eq!(day(at(time), now, &harare()), words);
    }
    assert_eq!(time(at("2026-01-02T09:05:59"), &harare()), "09:05");
}

#[test]
fn a_time_that_can_not_be_is_left_out() {
    assert_eq!(day(i64::MAX, 0, &harare()), "");
    assert_eq!(time(i64::MAX, &harare()), "");
    assert_eq!(when(i64::MAX, 0, &harare()), "");
    assert_eq!(day_and_time(i64::MAX, 0, &harare()), "");
}
