//
//  Zoba
//  guides_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for guides.

#![allow(clippy::unwrap_used, reason = "tests may be blunt")]

use std::{collections::HashSet, fs};

use zoba_file::{Blend, Key, Kind};

use super::*;

/// Words between backticks.
fn quoted(text: &str) -> impl Iterator<Item = &str> {
    text.split('`').skip(1).step_by(2)
}

#[test]
fn every_guide_can_be_read() {
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/guides");
    let on_disk = fs::read_dir(folder).unwrap().count();
    assert_eq!(on_disk, FILES.len(), "a file isn't in the list");
    let mut names = HashSet::new();
    for guide in Guide::all() {
        let name = guide.name;
        assert!(
            !guide.title.is_empty() && guide.text.len() > 1_000,
            "{name}"
        );
        assert!((40..190).contains(&guide.about.len()), "{name}");
        assert!(names.insert(name), "{name} is there twice");
        for other in &guide.also {
            assert!(names.insert(other), "{other} is there twice");
            assert_eq!(*other, other.to_lowercase().replace(' ', "-"));
        }
        for other in &guide.with {
            assert!(Guide::named(other).is_some(), "{name} is with {other}");
        }
    }
    for shelf in Shelf::ALL {
        assert!(Guide::all().iter().any(|guide| guide.shelf == shelf));
        assert!(!shelf.title().is_empty());
    }
}

#[test]
fn guides_only_name_guides_that_are_there() {
    for guide in Guide::all() {
        // As in "see the guide `type`", "the guides `shaders` and `scripts`"
        // and "See `charts`".
        for start in [
            "the guide `",
            "The guides `",
            "the guides `",
            "See `",
            "see `",
        ] {
            for rest in guide.text.split(start).skip(1) {
                let (one, rest) = rest.split_once('`').unwrap();
                assert!(Guide::named(one).is_some(), "{}: {one}", guide.name);
                if let Some(other) = rest.strip_prefix(" and `") {
                    let other = other.split('`').next().unwrap();
                    assert!(Guide::named(other).is_some(), "{}: {other}", guide.name);
                }
            }
        }
    }
}

#[test]
fn whatever_pen_calls_them_they_are_found() {
    let pens = [
        ("execute", "drawing"),
        ("schema", "format"),
        ("components", "components"),
        ("logo", "logo"),
        ("composition", "composition"),
        ("goodies", "shaders"),
        ("new-design", "start"),
        ("code", "code"),
        ("landing-page.md", "website"),
        ("Mobile App", "phone"),
        ("web_app", "app"),
        ("make-website-responsive", "responsive"),
        ("add-stacked-animations", "motion"),
    ];
    for (asked, name) in pens {
        assert_eq!(Guide::named(asked).map(|guide| guide.name), Some(name));
    }
    assert!(Guide::named("knitting").is_none());
}

#[test]
fn a_brief_brings_the_guides_it_needs() {
    let first = |brief: &str| Guide::for_brief(brief).first().map(|guide| guide.name);
    let all = [
        ("A landing page for a bakery in Mbare", "website"),
        ("Two screens of a mobile app for savings groups", "phone"),
        ("An admin dashboard for a bus company", "app"),
        ("Posters for the jazz night", "poster"),
        ("A pitch deck, ten slides", "slides"),
        ("Three ideas for a logo", "logo"),
        ("Implement this screen in Flutter", "code"),
        ("Make a QR code", "scripts"),
    ];
    for (brief, name) in all {
        assert_eq!(first(brief), Some(name), "{brief}");
    }
    assert_eq!(first("Something for Tariro"), None);
    // What is made comes before how to do it well.
    let shelves: Vec<Shelf> = Guide::for_brief("A chart in a dashboard, in good colours")
        .iter()
        .map(|guide| guide.shelf)
        .collect();
    assert_eq!(shelves[0], Shelf::Jobs);
    assert!(shelves[1..].contains(&Shelf::Craft));
}

#[test]
fn the_format_has_every_key_and_word() {
    let text = Guide::named("format").unwrap().text;
    let words: HashSet<&str> = quoted(text)
        .flat_map(|words| words.split(|letter: char| !letter.is_ascii_alphanumeric()))
        .collect();
    // How a file says what `replace` did, and what an import couldn't use.
    let not_for_agents = [Key::Replaces, Key::Pen];
    let missing: Vec<&str> = Key::ALL
        .iter()
        .filter(|key| !not_for_agents.contains(key))
        .map(|key| key.name())
        .filter(|name| !words.contains(name))
        .collect();
    assert_eq!(missing, [""; 0]);
    for kind in Kind::ALL {
        let row = format!("| `{}` |", kind.name());
        assert!(text.contains(&row), "{row}");
    }
    for blend in Blend::ALL {
        assert!(text.contains(blend.word()), "{}", blend.word());
    }
}
