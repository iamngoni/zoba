//
//  Zoba
//  words_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use proptest::prelude::*;
use zoba_file::testing::config;

use super::*;

fn of(text: &str) -> Words<'_> {
    Words::of(text).unwrap()
}

fn ways(text: &str) -> Vec<String> {
    let ways = of(text).ways();
    ways.iter().map(|way| way.join(" ")).collect()
}

#[test]
fn a_sentence_is_about_what_it_starts_with() {
    let long = "A cosy, small bakery with warm morning light and wooden shelves";
    assert_eq!(
        ways(long),
        ["cosy", "cosy bakery", "cosy light", "cosy shelves"]
    );
    let long = "a cosy small bakery with warm morning light and wooden shelves";
    assert_eq!(
        ways(long),
        [
            "small bakery",
            "bakery",
            "bakery light",
            "bakery shelves",
            "cosy bakery"
        ]
    );
    // What somebody is doing isn't who it is.
    assert_eq!(
        ways("photo of a woman laughing in the rain"),
        [
            "woman laughing rain",
            "woman laughing",
            "woman rain",
            "woman"
        ]
    );
    assert_eq!(ways("running"), ["running"]);
    assert_eq!(
        ways("fresh bread on a table"),
        ["fresh bread table", "fresh bread", "bread table", "bread"]
    );
    assert_eq!(of(long).short(), ["small", "bakery"]);
}

#[test]
fn there_is_nothing_to_look_for_without_words() {
    for text in ["", " ,. ", "the photo of a", "–"] {
        assert_eq!(Words::of(text), None, "{text}");
    }
}

#[test]
fn a_street_is_wanted_where_it_is() {
    if fs::metadata(DICTIONARY).is_err() {
        return;
    }
    let street = of("harare city street");
    assert_eq!(street.names, ["harare"]);
    assert_eq!(
        ways("harare city street"),
        [
            "harare city street",
            "harare street",
            "harare city",
            "harare"
        ]
    );
    let fit = |title: &str| street.fit(title, "");
    assert!(fit("City street in Lima") < 0.5);
    assert!(!street.is_met_by(fit("City street in Lima")));
    assert!(street.is_met_by(fit("First Street, Harare, Zimbabwe")));
    // Endings don't make a word a name.
    let plain = "shelves laughing cities stopped wooden nicest quickly babies runner bodies";
    assert_eq!(of(plain).names, [""; 0]);
    assert_eq!(
        of("Ngoni's bread in Bulawayo").names,
        ["Ngoni's", "Bulawayo"]
    );
}

#[test]
fn a_picture_fits_when_its_title_says_so() {
    let own = of("fresh bread on a table");
    let near = |one: f64, other: f64| (one - other).abs() < 1e-9;
    assert!(near(own.fit("Fresh breads, on the tables", ""), 1.0));
    assert!(near(own.fit("Loaf", "bread|food on tables|fresh"), 0.8));
    assert!(near(own.fit("Bread", ""), 1.0 / 3.0));
    assert!(near(own.fit("Freshwater tablecloths, broad", ""), 0.0));
    let long = of("a cosy small bakery with warm morning light and wooden shelves");
    let bakery = long.fit("The Bakery", "");
    assert!(near(bakery, 4.0 / 11.0), "{bakery}");
    assert!(!long.is_met_by(bakery));
    assert!(long.is_met_by(long.fit("Small bakery", "")));
    assert!(long.fit("Warm light", "") < bakery);
}

#[test]
fn words_are_there_or_not() {
    let own = of("Old bicycles, close-up");
    assert!(own.has(&["old"]));
    assert!(!own.has(&["new", "bicycle"]));
}

proptest! {
    #![proptest_config(config(128))]

    #[test]
    fn whatever_somebody_writes_there_is_a_way_to_ask_for_it(text in ".{0,80}") {
        let Some(own) = Words::of(&text) else { return Ok(()) };
        let ways = own.ways();
        prop_assert!((1..=5).contains(&ways.len()));
        for way in &ways {
            prop_assert!(!way.is_empty());
            prop_assert!(way.iter().all(|word| text.contains(word)));
        }
        prop_assert_eq!(&own.short(), &ways[0]);
    }

    #[test]
    fn what_says_everything_fits_best(
        words in prop::collection::vec("[a-z]{4,9}", 1..8),
        title in "[a-z ]{0,40}",
    ) {
        let text = words.join(" ");
        let Some(own) = Words::of(&text) else { return Ok(()) };
        let all = own.fit(&text, "");
        prop_assert!((all - 1.0).abs() < 1e-9);
        let some = own.fit(&title, "");
        prop_assert!((0.0..=1.0).contains(&some));
        prop_assert!(own.fit(&title, &text) >= some);
    }
}
