//
//  Zoba
//  who_tests.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for authors and clocks.

use super::*;

#[test]
fn authors_are_written_down_and_read_again() {
    let agent = Author::Agent {
        name: "Claude".into(),
        session: "s3ss10n1".into(),
    };
    for (author, json, name) in [
        (Author::User, r#""user""#, "the user"),
        (
            agent,
            r#"{"agent":{"name":"Claude","session":"s3ss10n1"}}"#,
            "Claude",
        ),
        (Author::Outside, r#""outside""#, "another program"),
        (Author::Zoba, r#""zoba""#, "Zoba"),
    ] {
        assert_eq!(serde_json::to_string(&author).unwrap(), json);
        assert_eq!(serde_json::from_str::<Author>(json).unwrap(), author);
        assert_eq!(author.to_string(), name);
        assert_eq!(author.is_user(), author.key() == "user");
    }
}

#[test]
fn a_stopped_clock_moves_when_told() {
    let clock = Clock::stopped_at(1_798_000_000);
    assert_eq!(clock.now(), 1_798_000_000_000);
    clock.clone().advance(1_500);
    assert_eq!(clock.now(), 1_798_000_001_500);
    let real = Clock::default();
    let before = real.now();
    real.advance(1_000_000_000);
    assert!(real.now() - before < 60_000);
}

#[test]
fn moments_have_days() {
    assert_eq!(moment(1_000).to_string(), "1970-01-01T00:00:01Z");
    let noon = 1_798_026_000_000;
    assert_eq!(day(noon), day(noon + 1));
    assert!(day(noon) < day(noon + 86_400_000));
    // A damaged time doesn't stop anything.
    assert_eq!(moment(i64::MAX), Timestamp::UNIX_EPOCH);
}
