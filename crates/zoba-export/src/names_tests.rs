//
//  Zoba
//  names_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for names that code can use.

use proptest::prelude::*;
use zoba_file::testing::config;

use super::*;

const CASES: [Case; 5] = [
    Case::Camel,
    Case::Pascal,
    Case::Snake,
    Case::Shout,
    Case::Kebab,
];

#[test]
fn a_name_is_written_the_way_its_language_does() {
    let all = |name: &str| CASES.map(|case| case.of(name));
    let soft = ["inkSoft", "InkSoft", "ink_soft", "INK_SOFT", "ink-soft"];
    for name in [
        "ink-soft",
        "ink/soft",
        "--ink soft",
        "inkSoft",
        "Ink_Soft",
        "INK-SOFT",
    ] {
        assert_eq!(all(name), soft, "{name}");
    }
    assert_eq!(Case::Kebab.of("HTMLPage 2xl"), "html-page-2xl");
    assert_eq!(Case::Camel.of("space/10"), "space10");
    assert_eq!(Case::Camel.of("card2Deep"), "card2Deep");
    assert_eq!(Case::Pascal.of("dueo-web"), "DueoWeb");
    assert_eq!(all(" / "), [""; 5]);
}

#[test]
fn a_name_a_language_cannot_take_says_what_it_is() {
    let mut names = Names::without(["light", "dark"]);
    let mut camel = |name: &str| names.give(name, "color", Case::Camel);
    assert_eq!(camel("default"), "defaultColor");
    assert_eq!(camel("dark"), "darkColor");
    assert_eq!(camel("100"), "color100");
    assert_eq!(camel("--"), "color");
    assert_eq!(camel("ink"), "ink");
    assert_eq!(camel("Ink"), "InkColor".replace("Ink", "ink"));
    assert_eq!(camel("ink"), "inkColor2");
    let mut snake = Names::default();
    assert_eq!(snake.give("self", "number", Case::Snake), "self_number");
    assert_eq!(snake.give("type", "text", Case::Snake), "type_text");
    assert_eq!(snake.give("a", "text", Case::Snake), "a");
    assert_eq!(snake.give("A", "text", Case::Snake), "a_text");
    assert_eq!(snake.give("a", "text", Case::Snake), "a_text_2");
}

#[test]
fn a_property_keeps_its_name_as_far_as_it_can() {
    let mut names = Names::default();
    let mut property = |name: &str| names.property(name);
    assert_eq!(property("ink-soft"), "ink-soft");
    assert_eq!(property("text/primary"), "text-primary");
    assert_eq!(property("--bg"), "bg");
    assert_eq!(property("accentSoft"), "accentSoft");
    assert_eq!(property("accent/green_dim"), "accent-green_dim");
    assert_eq!(property("kit:ink"), "kit-ink");
    assert_eq!(property("text primary"), "text-primary-2");
    assert_eq!(property("€"), "var");
}

proptest! {
    #![proptest_config(config(256))]

    /// Whatever variables are called, every one gets a name of its own that
    /// starts with a letter and has nothing odd in it.
    #[test]
    fn every_variable_gets_a_name_that_works(
        given in proptest::collection::vec(prop_oneof!["[a-cA-C/ _-]{0,4}", "(for|self|type|2xl)", ".{0,20}"], 1..20),
        case in 0..5_usize,
    ) {
        let case = CASES[case];
        let mut names = Names::default();
        let made: Vec<String> = given.iter().map(|name| names.give(name, "color", case)).collect();
        let different: HashSet<String> = made.iter().map(|name| name.to_lowercase()).collect();
        prop_assert_eq!(different.len(), made.len());
        for name in &made {
            prop_assert!(!name.is_empty() && !name.starts_with(char::is_numeric), "{}", name);
            let is_fine = |letter: char| letter.is_alphanumeric() || letter == '_' || (letter == '-' && case == Case::Kebab);
            prop_assert!(name.chars().all(is_fine), "{}", name);
            prop_assert!(!TAKEN.split(' ').any(|taken| taken == name), "{}", name);
        }
    }

    #[test]
    fn every_property_gets_a_name_that_works(
        given in proptest::collection::vec(prop_oneof!["[a-c/ _-]{0,4}", ".{0,20}"], 1..20),
    ) {
        let mut names = Names::default();
        let made: Vec<String> = given.iter().map(|name| names.property(name)).collect();
        let different: HashSet<&String> = made.iter().collect();
        prop_assert_eq!(different.len(), made.len());
        for name in &made {
            prop_assert!(!name.is_empty() && !name.starts_with('-'), "{}", name);
            prop_assert!(name.chars().all(|letter| letter.is_alphanumeric() || matches!(letter, '-' | '_')));
        }
    }
}
