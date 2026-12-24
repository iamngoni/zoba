//
//  Zoba
//  search_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use proptest::prelude::*;

use super::*;

fn found<'a>(wanted: &str, all: &[&'a str]) -> Vec<&'a str> {
    let names = all.iter().copied();
    let all = best(&Wanted::new(wanted), names, |name| {
        ((*name).to_owned(), String::new())
    });
    all.into_iter().map(|(name, _)| name).collect()
}

#[test]
fn the_best_fit_comes_first() {
    let all = [
        "Align left",
        "Bring to the front",
        "Bill row",
        "Playbill",
        "Send to the back",
        "Bills",
        "billRowLarge",
    ];
    assert_eq!(
        found("bill", &all),
        ["Bill row", "billRowLarge", "Bills", "Playbill"]
    );
    assert_eq!(found("ROW", &all), ["Bill row", "billRowLarge"]);
    assert_eq!(found("back send", &all), ["Send to the back"]);
    assert_eq!(
        found("br", &all),
        ["Bring to the front", "Bill row", "billRowLarge"]
    );
    assert!(found("zebra", &all).is_empty());
    // Nothing in particular is everything, as it was.
    assert_eq!(found("  ", &all), all);
}

#[test]
fn other_words_find_it_too_but_come_later() {
    let all = [("Unite", "boolean join"), ("Join lines", "")];
    let found = best(&Wanted::new("join"), all, |(name, others)| {
        ((*name).to_owned(), (*others).to_owned())
    });
    let names: Vec<&str> = found.iter().map(|((name, _), _)| *name).collect();
    assert_eq!(names, ["Join lines", "Unite"]);
    assert_eq!(found[0].1.letters, vec![0..4]);
    assert!(found[1].1.letters.is_empty());
}

#[test]
fn the_letters_that_fit_can_be_shown() {
    let letters = |wanted: &str, name: &str| {
        let fit = Wanted::new(wanted).fit(name, "").unwrap();
        fit.letters
            .into_iter()
            .map(|range| name[range].to_owned())
            .collect::<Vec<_>>()
    };
    assert_eq!(letters("ro bi", "Bill row"), ["Bi", "ro"]);
    assert_eq!(letters("br", "Bill row"), ["B", "r"]);
    assert_eq!(letters("écran", "Un écran ÉCRAN"), ["écran"]);
    assert_eq!(letters("24", "icon24"), ["24"]);
}

proptest! {
    #![proptest_config(zoba_file::testing::config(256))]

    #[test]
    fn the_letters_are_always_in_the_name(name in "\\PC{0,24}", wanted in "\\PC{0,8}") {
        if let Some(fit) = Wanted::new(&wanted).fit(&name, "") {
            for range in fit.letters {
                prop_assert!(name.get(range).is_some());
            }
        }
    }

    #[test]
    fn a_part_of_a_word_finds_it(name in "[A-Za-z]{3,12}( [A-Za-z]{3,12})?", start in 0usize..4, long in 1usize..5) {
        let first = name.split(' ').next().unwrap();
        let start = start.min(first.len() - 1);
        let part = &first[start..(start + long).min(first.len())];
        prop_assert!(Wanted::new(part).fit(&name, "").is_some());
    }
}
