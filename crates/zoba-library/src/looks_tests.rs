//
//  Zoba
//  looks_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for looks.

#![allow(clippy::unwrap_used, reason = "tests may be blunt")]

use super::*;

#[test]
fn every_look_can_be_read() {
    assert_eq!(Look::all().len(), FILES.len());
    let on_disk = std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/looks")).unwrap();
    assert_eq!(on_disk.count(), FILES.len(), "a file isn't in the list");
    for look in Look::all() {
        let name = look.name;
        assert!(!look.title.is_empty() && !look.about.is_empty(), "{name}");
        assert!(look.about.len() < 110, "{name}: {}", look.about.len());
        assert!(look.suits.len() > 5 && look.feels.len() > 3, "{name}");
        let parts = [
            "Idea:",
            "Type:",
            "Colour:",
            "Space:",
            "Pictures:",
            "Prompt:",
            "Signature:",
            "Not:",
        ];
        let places: Vec<_> = parts
            .iter()
            .map(|part| look.text_about.find(part))
            .collect();
        assert!(places.iter().all(Option::is_some), "{name}: {places:?}");
        assert!(places.is_sorted(), "{name}: {places:?}");
    }
}

#[test]
fn everything_can_be_read_in_light_and_dark() {
    let mut wrong = Vec::new();
    for look in Look::all() {
        for (mode, tone) in ["light", "dark"].iter().zip(look.tones(None)) {
            for what in tone.unreadable() {
                wrong.push(format!("{} in {mode}: {what}", look.name));
            }
        }
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
    // And a colour that can't be read is noticed.
    let mut weak = Look::all()[0].tones(None)[0];
    weak.ink_soft = Color::rgb(180, 180, 180);
    weak.second_ink = Color::rgb(240, 220, 90);
    let said = weak.unreadable();
    assert_eq!(said.len(), 2, "{said:?}");
    assert!(said[0].starts_with("ink-soft #B4B4B4 has "), "{said:?}");
}

#[test]
fn fonts_are_ones_zoba_can_get() {
    for look in Look::all() {
        for font in [look.display, look.text, look.label, look.mono] {
            let family = zoba_fonts::known(font.name);
            let family = family.unwrap_or_else(|| panic!("{}: no {}", look.name, font.name));
            assert_eq!(&*family.name, font.name, "{}", look.name);
            assert!(
                family.weights.contains(&font.weight),
                "{}: {font:?}",
                look.name
            );
        }
    }
}

#[test]
fn looks_are_found_by_name_and_by_what_is_made() {
    assert_eq!(Look::named(" Ledger ").unwrap().name, "ledger");
    assert!(Look::named("no such look").is_none());
    let first = |brief: &str| Look::for_brief(brief).first().map(|look| look.name);
    assert_eq!(
        first("An app for savings and loans at a bank"),
        Some("ledger")
    );
    assert_eq!(
        first("A dashboard for monitoring servers"),
        Some("nightshift")
    );
    // A name counts more than anything else.
    assert_eq!(first("A bank's app that looks like velvet"), Some("velvet"));
    assert_eq!(first("Something"), None);
    // Every look can be found by what it says it suits.
    for look in Look::all() {
        let brief = format!("{}, {}", look.suits.join(", "), look.feels.join(", "));
        assert_eq!(first(&brief), Some(look.name));
    }
}

#[test]
fn an_accent_of_ones_own_leaves_the_rest() {
    let look = Look::named("ledger").unwrap();
    let plum: Color = "#7A1535".parse().unwrap();
    let [light, dark] = look.tones(Some(plum));
    assert_eq!(light.accent, plum, "it can be seen as it is");
    assert_ne!(dark.accent, plum, "it is too dark for the dark");
    let [own, _] = look.tones(None);
    assert_eq!(
        (light.ground, light.ink, light.good),
        (own.ground, own.ink, own.good)
    );
    assert_ne!(light.accent_soft, own.accent_soft);
}
