//
//  Zoba
//  sense_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

#[cfg(target_os = "macos")]
use std::collections::HashSet;

use proptest::prelude::*;
use zoba_file::testing::config;

#[cfg(target_os = "macos")]
use super::system::NEAR;
use super::*;

#[cfg(target_os = "macos")]
fn signs(word: &str) -> Vec<&'static str> {
    let sense = Sense::new();
    let plain = sense.plain(word).unwrap_or_default();
    let signs = sense.signs(&plain);
    signs.into_iter().map(|(own, _)| own).collect()
}

#[cfg(target_os = "macos")]
fn classes(text: &str) -> Vec<Class> {
    let words: Vec<_> = text.split(' ').collect();
    Sense::new().classes(text, &words)
}

#[cfg(target_os = "macos")]
#[test]
fn everything_in_the_table_can_be_seen() {
    let mut words = HashSet::new();
    for (names, things) in MEANS {
        for name in names.split(' ') {
            assert!(
                !name.is_empty() && words.insert(name),
                "{name:?} is there twice"
            );
        }
        for own in things.split(' ') {
            assert!(thing(own).is_some(), "{own:?}");
        }
    }
}

#[cfg(target_os = "macos")]
#[test]
fn a_word_says_what_would_be_seen() {
    // Its own name, also for several of them.
    assert_eq!(signs("Bread"), ["bread"]);
    assert_eq!(signs("tomatoes"), ["tomato"]);
    assert_eq!(signs("plants"), ["plant"]);
    // What the table says.
    assert_eq!(signs("farmers"), ["people", "adult"]);
    assert_eq!(signs("skyline")[0], "cityscape");
    // What means nearly the same.
    assert!(signs("puppy").contains(&"kitten") || signs("puppy").contains(&"dog"));
    assert!(signs("cafe").contains(&"restaurant"));
    for (_, close) in Sense::new().signs("cafe") {
        assert!((NEAR..=1.0).contains(&close));
    }
    // What nobody can see.
    for word in ["zorgle", "abstract", "", "42"] {
        assert_eq!(signs(word), [""; 0], "{word}");
    }
}

#[cfg(target_os = "macos")]
#[test]
fn british_words_are_known_too() {
    let sense = Sense::new();
    for (british, american) in [
        ("Cosy", "cozy"),
        ("colours", "colors"),
        ("neighbourhood", "neighborhood"),
        ("favourite", "favorite"),
        ("centre", "center"),
        ("fibre", "fiber"),
        ("organised", "organized"),
        ("tyres", "tires"),
        ("lorry's", "truck"),
        ("travelling", "travelling"),
        ("flour", "flour"),
    ] {
        assert_eq!(sense.plain(british).as_deref(), Some(american), "{british}");
    }
    for name in ["Harare", "zorgle", "Nairobi"] {
        assert_eq!(sense.plain(name), None, "{name}");
    }
    assert_eq!(signs("lorry"), ["truck"]);
    for (_, american) in BRITISH {
        assert!(sense.plain(american).is_some(), "{american}");
    }
}

#[cfg(target_os = "macos")]
#[test]
fn some_words_belong_together() {
    assert_eq!(pair("living", "room"), Some("living_room"));
    assert_eq!(pair("solar", "panels"), Some("solar_panel"));
    assert_eq!(pair("hot", "dog"), Some("hotdog"));
    assert_eq!(pair("fresh", "bread"), None);
}

#[cfg(target_os = "macos")]
#[test]
fn names_say_most() {
    use Class::{Name, Noun, Other, Verb};
    assert_eq!(classes("Harare skyline"), [Name, Noun]);
    assert_eq!(classes("harare city"), [Name, Noun]);
    assert_eq!(classes("Skyline of Bulawayo")[2], Name);
    assert_eq!(classes("Table Mountain from above")[..2], [Name, Name]);
    // The first word of a sentence isn't somebody because of its size.
    assert_eq!(classes("Laptop on a desk")[0], Noun);
    assert_eq!(classes("woman working on a laptop")[..2], [Noun, Verb]);
    assert_eq!(classes("team meeting in an office")[..2], [Noun, Noun]);
    assert_eq!(classes("modern living room")[0], Other);
    // Signs before a word count as what they are.
    assert_eq!(classes("🍞é Harare")[1], Name);
}

proptest! {
    #![proptest_config(config(64))]

    #[test]
    fn whatever_is_written_has_a_class_and_perhaps_signs(text in ".{0,60}") {
        let sense = Sense::new();
        let words: Vec<_> = text.split_whitespace().collect();
        prop_assert_eq!(sense.classes(&text, &words).len(), words.len());
        for word in words {
            let plain = sense.plain(word).unwrap_or_default();
            for (name, close) in sense.signs(&plain) {
                prop_assert!(THINGS.iter().any(|own| own == name));
                prop_assert!(close > 0.0 && close < 1.01);
            }
        }
    }
}
