//
//  Zoba
//  sheet_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for texts with facts above them.

#![allow(clippy::unwrap_used, reason = "tests may be blunt")]

use super::*;

const LEDGER: &str =
    "title: Ledger\nfeels: calm,  exact, \nfirst:\n---\nRows: and rules.\n\n---\nMore.\n";

#[test]
fn facts_stand_above_the_text() {
    let sheet = Sheet::read(LEDGER);
    assert_eq!(sheet.fact("title"), "Ledger");
    assert_eq!(sheet.list("feels"), ["calm", "exact"]);
    assert_eq!((sheet.fact("first"), sheet.fact("last")), ("", ""));
    assert!(sheet.list("last").is_empty());
    assert_eq!(sheet.text, "Rows: and rules.\n\n---\nMore.");
    // Without facts it is all text.
    let plain = Sheet::read("Only: words");
    assert_eq!((plain.fact("Only"), plain.text), ("", "Only: words"));
}

#[test]
fn words_of_a_brief_are_whole_ones() {
    let brief = Brief::new("Two Posters, and a landing-page for Mbare’s bus stop!");
    let fits = |word: &str| super::fits(&[word], &brief) == 1;
    assert!(fits("poster") && fits("landing page") && fits("BUS") && fits("mbare s"));
    assert!(!fits("post") && !fits("page for b") && !fits("land"));
    assert_eq!(super::fits(&["poster", "bus", "train"], &brief), 2);
    assert!(!Brief::new("").has("poster"));
    // More than one of something that ends in s.
    assert!(Brief::new("glasses").has("glass"));
}
