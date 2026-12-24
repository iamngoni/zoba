//
//  Zoba
//  past_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use proptest::prelude::*;
use zoba_engine::Note;
use zoba_file::testing::config;

use super::*;
use crate::testing::NOW;

const DAY: i64 = 86_400;

fn claude() -> Author {
    Author::Agent {
        name: "Claude".into(),
        session: "one".into(),
    }
}

fn version(revision: u64, seconds_ago: i64, by: Author, what: &str, turn: Turn) -> Version {
    let at = (NOW - seconds_ago) * 1000;
    let note = Note {
        revision,
        at,
        by,
        what: what.into(),
        turn,
    };
    Version {
        revision,
        at,
        note: Some(note),
        name: None,
    }
}

fn unknown(revision: u64, seconds_ago: i64) -> Version {
    Version {
        revision,
        at: (NOW - seconds_ago) * 1000,
        note: None,
        name: None,
    }
}

fn typed(revision: u64, turn: Turn) -> Version {
    version(revision, 0, Author::User, "Typed", turn)
}

fn ranges(steps: &[Step]) -> Vec<(u64, u64)> {
    let ends = |own: &Step| (*own.versions.start(), *own.versions.end());
    steps.iter().map(ends).collect()
}

#[test]
fn what_was_done_in_one_go_is_one_step() {
    let versions = [
        typed(9, Turn::More),
        typed(8, Turn::More),
        typed(7, Turn::New),
        typed(6, Turn::New),
        unknown(5, 60),
    ];
    let all = steps(&versions, true);
    assert_eq!(ranges(&all), [(7, 9), (6, 6), (5, 5)]);
    assert_eq!((all[0].version(), all[0].at), (9, NOW));
    assert_eq!(&*all[2].what, "How it was at first");
    assert_eq!(all[2].by, None);
    // There may be more of them that weren't read yet.
    assert_eq!(&*steps(&versions, false)[2].what, "How it was that day");
    assert_eq!(steps(&[], true), []);
}

#[test]
fn what_somebody_did_in_between_keeps_steps_apart() {
    let between = version(8, 0, claude(), "Moved a card", Turn::New);
    let versions = [typed(9, Turn::More), between, typed(7, Turn::New)];
    assert_eq!(ranges(&steps(&versions, true)), [(9, 9), (8, 8), (7, 7)]);
    // So does a name, because that version can be gone back to.
    let mut versions = [
        typed(9, Turn::More),
        typed(8, Turn::More),
        typed(7, Turn::New),
    ];
    versions[1].name = Some("Good".into());
    let all = steps(&versions, true);
    assert_eq!(ranges(&all), [(9, 9), (7, 8)]);
    assert_eq!((&**all[1].title(), &*all[1].what), ("Good", "Typed"));
    // And versions that are gone.
    let versions = [typed(9, Turn::More), typed(4, Turn::New)];
    assert_eq!(ranges(&steps(&versions, true)), [(9, 9), (4, 4)]);
}

#[test]
fn a_step_says_who_did_what_and_when() {
    let mut versions = vec![
        version(4, 60, claude(), "Moved a card", Turn::Undo(1)),
        version(3, DAY, Author::Outside, "Changed", Turn::New),
        version(2, 2 * DAY, Author::User, "Typed", Turn::New),
        unknown(1, 30 * DAY),
    ];
    let about = |versions: &[Version]| -> Vec<(String, String)> {
        let all = steps(versions, true).into_iter();
        let said = |own: Step| (own.title().to_string(), own.about(NOW, &TimeZone::UTC));
        all.map(said).collect()
    };
    let pair = |one: &str, other: &str| (one.to_owned(), other.to_owned());
    assert_eq!(
        about(&versions),
        [
            pair("Took back “Moved a card”", "Claude, 11:59, version 4"),
            pair("Changed", "Another program, Yesterday 12:00, version 3"),
            pair("Typed", "You, Tuesday 12:00, version 2"),
            pair("How it was at first", "24 November, 12:00, version 1"),
        ]
    );
    versions[2].name = Some("Launch".into());
    versions[3].name = Some("Start".into());
    let all = about(&versions);
    assert_eq!(
        all[2],
        pair("Launch", "You: Typed, Tuesday 12:00, version 2")
    );
    let start = "How it was at first, 24 November, 12:00, version 1";
    assert_eq!(all[3], pair("Start", start));
}

#[test]
fn every_day_has_a_heading() {
    let versions = [
        version(5, 60, claude(), "a", Turn::New),
        version(4, 120, Author::User, "b", Turn::New),
        version(3, DAY, Author::User, "c", Turn::New),
        version(2, 3 * DAY, Author::User, "d", Turn::New),
        version(1, 3 * DAY + 60, Author::User, "e", Turn::New),
    ];
    let steps = steps(&versions, true);
    let day = |own: &str| Line::Day(own.to_owned());
    assert_eq!(
        lines(&steps, NOW, &TimeZone::UTC),
        [
            day("Today"),
            Line::Step(0),
            Line::Step(1),
            day("Yesterday"),
            Line::Step(2),
            day("Monday 21 December"),
            Line::Step(3),
            Line::Step(4),
        ]
    );
    assert_eq!(lines(&[], NOW, &TimeZone::UTC), []);
}

proptest! {
    #![proptest_config(config(256))]

    #[test]
    fn every_version_is_in_exactly_one_step(
        all in prop::collection::vec((0..3_u8, 0..3_u8, 0..4_u8), 0..40),
    ) {
        let count = all.len() as u64;
        let versions: Vec<Version> = all
            .iter()
            .zip((1..=count).rev())
            .map(|((by, turn, name), revision)| {
                let by = if *by == 0 { claude() } else { Author::User };
                let turn = if *turn == 0 { Turn::New } else { Turn::More };
                let mut own = version(revision, 0, by, "a", turn);
                own.name = (*name == 0).then(|| "b".into());
                own
            })
            .collect();
        let steps = steps(&versions, true);
        // They follow each other without a gap, from the last to the first.
        let mut next = count;
        for step in &steps {
            prop_assert_eq!(*step.versions.end(), next);
            next = *step.versions.start() - 1;
            let own = versions.iter().filter(|own| step.versions.contains(&own.revision));
            let by = |own: &Version| own.note.as_ref().map(|note| note.by.clone());
            prop_assert!(own.clone().all(|own| by(own) == step.by));
            // Only the last of them can have a name.
            let named = own.filter(|own| own.name.is_some());
            prop_assert!(named.clone().all(|own| own.revision == step.version()));
            prop_assert_eq!(named.count(), usize::from(step.name.is_some()));
        }
        prop_assert_eq!(next, 0);
    }
}
