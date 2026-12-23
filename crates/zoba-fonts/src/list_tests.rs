//
//  Zoba
//  list_tests.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for the list of families.

#![allow(clippy::unwrap_used, reason = "tests may be blunt")]

use proptest::prelude::*;
use serde_json::json;

use super::*;

fn names(found: &[Family]) -> Vec<&str> {
    found.iter().map(|family| &*family.name).collect()
}

#[test]
fn every_family_can_be_read() {
    let list = List::built_in();
    assert_eq!(list.families().len(), 1961);
    for family in list.families() {
        assert_eq!(list.name(&family.name).as_ref(), Some(&family.name));
        assert!(family.weights.is_sorted(), "{family:?}");
    }
    let inter = list
        .families()
        .iter()
        .find(|family| &*family.name == "Inter")
        .unwrap();
    assert_eq!(inter.weights, [100, 200, 300, 400, 500, 600, 700, 800, 900]);
    assert!(inter.varies && inter.has_italic && inter.kind == Kind::Sans);
    let bebas = &list.search("Bebas Neue", 1)[0];
    assert_eq!(bebas.weights, [400]);
    assert!(!bebas.varies && !bebas.has_italic);
}

#[test]
fn a_family_is_known_however_it_is_written() {
    let list = List::built_in();
    for (asked, name) in [
        ("inter", "Inter"),
        ("Inter Variable", "Inter"),
        ("Inter var", "Inter"),
        ("Geist Sans", "Geist"),
        ("IBMPlexMono", "IBM Plex Mono"),
        ("DM Sans", "DM Sans"),
        ("Playfair_Display", "Playfair Display"),
        ("material symbols rounded", "Material Symbols Rounded"),
    ] {
        assert_eq!(list.name(asked).as_deref(), Some(name), "{asked}");
    }
    assert_eq!(list.name("Helvetica Neue"), None);
    assert_eq!(list.name(""), None);
}

#[test]
fn families_are_found_by_name_and_by_kind() {
    let list = List::built_in();
    assert_eq!(names(&list.search("inter", 2)), ["Inter", "Inter Tight"]);
    assert_eq!(names(&list.search("", 3)), names(&list.families()[..3]));
    assert!(names(&list.search("condensed roboto", 5)).contains(&"Roboto Condensed"));
    let mono = list.search("mono", 40);
    assert!(mono.iter().any(|family| &*family.name == "Inconsolata"));
    let script = list.search("handwriting", 10);
    assert!(script.iter().all(|family| family.kind == Kind::Script));
    assert_eq!(list.search("no such font", 5), []);
}

#[test]
fn kinds_have_words() {
    for (word, theirs, kind) in Kind::ALL {
        assert_eq!(kind.word(), word);
        assert_eq!(Kind::named(theirs), Some(kind));
        assert_eq!(Kind::named(&word.to_uppercase()), Some(kind));
    }
    assert_eq!(Kind::named("sandwich"), None);
}

#[test]
fn lines_that_are_not_families_are_skipped() {
    let list =
        List::read("Good\tsans\t400\t\nno tabs\nBad\tsofa\t400\t\n\tsans\t400\t\nNone\tsans\t\t");
    assert_eq!(names(list.families()), ["Good"]);
}

fn google(count: usize) -> Vec<u8> {
    let families: Vec<_> = (0..count)
        .map(|at| {
            json!({
                "family": format!("Font {at}"), "category": "Monospace", "popularity": count - at,
                "fonts": {"400": {}, "400i": {}, "700": {}},
                "axes": if at % 2 == 0 { json!([{"tag": "wght"}]) } else { json!([]) },
            })
        })
        .collect();
    json!({"familyMetadataList": families})
        .to_string()
        .into_bytes()
}

#[test]
fn googles_own_list_can_be_read() {
    let list = List::read(&from_google(&google(1200)).unwrap());
    assert_eq!(list.families().len(), 1200);
    let first = &list.families()[0];
    assert_eq!(&*first.name, "Font 1199", "the most used comes first");
    assert_eq!(first.weights, [400, 700]);
    assert!(first.has_italic && !first.varies && first.kind == Kind::Mono);
    assert!(list.families()[1].varies);
}

#[test]
fn what_is_not_googles_list_is_refused() {
    assert_eq!(from_google(&google(20)), None, "far too short");
    assert_eq!(from_google(b"{}"), None);
    assert_eq!(from_google(b"<html>Please sign in</html>"), None);
}

proptest! {
    #![proptest_config(zoba_file::testing::config(64))]

    /// Searching never fails, keeps to the most it may find, and finds what it
    /// was given the name of.
    #[test]
    fn any_name_finds_itself(at in 0_usize..1961, words in ".{0,12}", most in 0_usize..20) {
        let list = List::built_in();
        let name = &list.families()[at].name;
        prop_assert!(names(&list.search(name, 60)).contains(&&**name), "{name}");
        prop_assert!(list.search(&words, most).len() <= most);
    }
}
