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
    let long = "a cosy small bakery with warm morning light and wooden shelves";
    assert_eq!(
        ways(long),
        [
            "bakery light",
            "small bakery",
            "bakery shelves",
            "cosy bakery",
            "cosy small"
        ]
    );
    assert_eq!(of(long).short(), ["bakery", "light"]);
    assert_eq!(ways("running"), ["running"]);
    assert_eq!(
        ways("happy family at the beach"),
        [
            "happy family beach",
            "family beach",
            "happy family",
            "family"
        ]
    );
    assert_eq!(
        ways("fresh bread on a wooden table"),
        ["bread table", "fresh bread", "bread"]
    );
    assert_eq!(
        of("fresh bread on a wooden table").short(),
        ["bread", "table"]
    );
    assert_eq!(
        ways("abstract blue gradient texture"),
        [
            "abstract blue gradient texture",
            "gradient texture",
            "abstract texture",
            "abstract blue",
            "texture"
        ]
    );
}

#[test]
fn what_somebody_does_isnt_who_it_is() {
    assert_eq!(
        ways("photo of a woman laughing in the rain"),
        [
            "woman laughing rain",
            "woman rain",
            "woman laughing",
            "woman"
        ]
    );
    // What comes after it is something else, with or without a word between.
    assert_eq!(
        ways("woman holding coffee"),
        [
            "woman holding coffee",
            "woman coffee",
            "woman holding",
            "woman"
        ]
    );
    assert_eq!(of("woman holding coffee").heads, ["woman", "coffee"]);
    assert_eq!(of("team meeting in an office").heads, ["meeting", "office"]);
    assert_eq!(of("running shoes on a track").heads, ["shoes", "track"]);
}

#[test]
fn some_words_are_never_taken_apart() {
    assert_eq!(
        ways("modern living room with plants"),
        [
            "living room plants",
            "living room",
            "modern room",
            "modern living",
            "room"
        ]
    );
}

#[test]
fn there_is_nothing_to_look_for_without_words() {
    for text in ["", " ,. ", "the photo of a", "–"] {
        assert_eq!(Words::of(text), None, "{text}");
    }
}

fn title(title: &str) -> Said<'_> {
    Said {
        title,
        ..Said::default()
    }
}

#[test]
fn a_street_is_wanted_where_it_is() {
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
    let fit = |own: &str| street.fit(title(own));
    assert!(!street.is_met_by(fit("City street in Lima")));
    assert!(street.is_met_by(fit("First Street, Harare, Zimbabwe")));
    assert_eq!(
        ways("Harare skyline at dusk"),
        ["Harare skyline dusk", "Harare skyline", "Harare"]
    );
}

#[test]
fn a_picture_fits_when_its_title_says_so() {
    let own = of("fresh bread on a wooden table");
    let near = |one: f64, other: f64| assert!((one - other).abs() < 1e-9, "{one} {other}");
    near(own.fit(title("Fresh breads, on the wooden tables")), 1.0);
    near(own.fit(title("Fresh bread")), 0.6);
    assert!(own.is_met_by(own.fit(title("Fresh bread"))));
    near(own.fit(title("Freshwater tablecloths, broad")), 0.0);
    // What it is filed under says nearly as much, and the small print less.
    let said = |kinds, about| Said {
        title: "A sandwich",
        kinds,
        about,
    };
    near(own.fit(said("bread|tables", "")), 0.9 * 3.0 / 5.0);
    let small_print = own.fit(said("", "Fresh food with bread on a wooden table"));
    near(small_print, (0.5 * 2.0 + 0.7 * 3.0) / 5.0);
    let long = of("a cosy small bakery with warm morning light and wooden shelves");
    let bakery = long.fit(title("The Bakery"));
    near(bakery, 4.0 / 11.0);
    assert!(!long.is_met_by(bakery));
    assert!(long.is_met_by(long.fit(title("Small bakery"))));
    assert!(long.fit(title("Warm light")) < bakery);
    // Most photos are named by Americans.
    near(of("grey harbour").fit(title("Gray harbor")), 1.0);
    near(of("grey harbour").fit(title("Grey harbours")), 1.0);
}

#[test]
#[cfg(target_os = "macos")]
fn the_mac_sees_whether_it_is_there() {
    let things = |all: &[(&str, f32)]| -> HashMap<String, f32> {
        all.iter()
            .map(|(own, sure)| ((*own).to_owned(), *sure))
            .collect()
    };
    let signs = of("happy family at the beach").signs();
    let family = things(&[
        ("people", 0.95),
        ("adult", 0.9),
        ("beach", 0.8),
        ("sky", 0.9),
    ]);
    let bench = things(&[("bench", 0.96), ("grass", 0.8)]);
    let sea = things(&[("beach", 0.9), ("ocean", 0.9)]);
    assert!(signs.seen(&family) > 0.9);
    assert!(signs.seen(&sea) > 0.3 && signs.seen(&sea) < 0.6);
    assert!(signs.seen(&bench) <= 0.0);
    assert!(signs.is_missing(&bench) && signs.is_missing(&sea));
    assert!(!signs.is_missing(&family));
    // Both words of a pair are one thing.
    let room = of("modern living room with plants").signs();
    let kitchen = things(&[("kitchen_room", 0.9), ("interior_room", 0.9)]);
    assert!(room.is_missing(&kitchen));
    assert!(!room.is_missing(&things(&[("living_room", 0.3)])));
    // Nobody knows what this looks like, so nothing is missing.
    let odd = of("zorgle").signs();
    assert!(odd.seen(&bench) <= 0.0 && !odd.is_missing(&bench));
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
        prop_assert!(ways.contains(&own.short()));
        prop_assert!(own.short().len() <= 2 || ways.iter().all(|way| way.len() > 2));
    }

    #[test]
    fn what_says_everything_fits_best(
        words in prop::collection::vec("[a-z]{4,9}", 1..8),
        name in "[a-z ]{0,40}",
    ) {
        let text = words.join(" ");
        let Some(own) = Words::of(&text) else { return Ok(()) };
        let all = own.fit(title(&text));
        prop_assert!((all - 1.0).abs() < 1e-9);
        let some = own.fit(title(&name));
        prop_assert!((0.0..=1.0).contains(&some));
        let kinds = Said { kinds: &text, ..title(&name) };
        let about = Said { about: &text, ..title(&name) };
        prop_assert!(own.fit(kinds) >= own.fit(about));
        prop_assert!(own.fit(about) >= some);
    }
}

#[test]
#[cfg(not(target_os = "macos"))]
fn nothing_is_missing_where_nobody_looks() {
    let signs = of("modern living room with plants").signs();
    assert!(!signs.is_missing(&HashMap::new()));
}
