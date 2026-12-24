//
//  Zoba
//  names_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for what the names of layers come to.

use proptest::prelude::*;

use super::*;

#[test]
fn some_names_say_what_a_layer_is() {
    let tags = [
        ("Button", Some("button")),
        ("Save button", Some("button")),
        ("Button/Primary, large", Some("button")),
        ("SaveBtn", Some("button")),
        ("Navbar", Some("nav")),
        ("Bottom navigation", Some("nav")),
        ("Tab bar", Some("nav")),
        ("Card header", Some("header")),
        ("Footer", Some("footer")),
        ("Side bar", Some("aside")),
        ("Hero", Some("section")),
        ("Buttons", None),
        ("Button row", None),
        ("Primary/Button", None),
        ("Subheader", None),
        ("", None),
    ];
    for (name, tag) in tags {
        assert_eq!(tag_for(name), tag, "{name}");
    }
}

#[test]
fn some_words_are_headings() {
    let tags = [
        ("H1", Some("h1")),
        ("Heading 3", Some("h3")),
        ("heading-6", Some("h6")),
        ("Page title", Some("h1")),
        ("Headline", Some("h1")),
        ("Card heading", Some("h2")),
        ("Section title", Some("h2")),
        ("H7", None),
        ("Title", None),
        ("Heading text", None),
    ];
    for (name, tag) in tags {
        assert_eq!(heading_for(name), tag, "{name}");
    }
}

#[test]
fn a_kind_is_not_a_name() {
    assert_eq!(own_name("frame"), None);
    assert_eq!(own_name("text"), None);
    assert_eq!(own_name("  "), None);
    assert_eq!(own_name("Frame 12"), Some("Frame 12"));
}

#[test]
fn classes_are_short_and_can_be_written() {
    let classes = [
        ("Card", "card"),
        ("Bill row / Rent", "bill-row-rent"),
        ("A very long name for one little box", "a-very-long-name"),
        ("2 columns", "layer-2-columns"),
        ("Straße", "straße"),
        ("🔥", "layer"),
        ("", "layer"),
    ];
    for (name, class) in classes {
        assert_eq!(class_for(name), class, "{name}");
    }
}

#[test]
fn a_button_with_only_an_icon_is_called_something() {
    let labels = [
        ("Close button", Some("x"), Some("Close")),
        ("CloseButton/Small", Some("x"), Some("Close")),
        ("Icon button", Some("chevron-left"), Some("Chevron left")),
        ("Button/Primary", Some("plus"), Some("Plus")),
        ("Button", None, None),
        ("Go back button", None, Some("Go back")),
    ];
    for (name, icon, label) in labels {
        assert_eq!(label_for(name, icon).as_deref(), label, "{name}");
    }
}

proptest! {
    #![proptest_config(zoba_file::testing::config(256))]

    /// Every name gives a class that a style sheet can have.
    #[test]
    fn every_name_gives_a_class(name in "\\PC{0,24}") {
        let class = class_for(&name);
        prop_assert!(!class.is_empty());
        prop_assert!(!class.starts_with(|first: char| first == '-' || first.is_ascii_digit()));
        let fits = |letter: char| letter == '-' || letter.is_alphanumeric();
        prop_assert!(class.chars().all(fits), "{class:?}");
        prop_assert!(class.split('-').count() <= WORDS + 1);
    }
}
