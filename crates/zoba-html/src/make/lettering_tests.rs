//
//  Zoba
//  lettering_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for how letters look.

use proptest::prelude::*;
use zoba_file::testing::config;

use super::*;
use crate::testing::{gallery, styles, words};

#[test]
fn features_are_named_as_fonts_name_them() {
    let own = |name: &str, value: &str| features(&styles(&[(name, value)]));
    for (value, wanted) in [
        ("tabular-nums", "tnum"),
        ("proportional-nums", "pnum"),
        ("lining-nums", "lnum"),
        ("oldstyle-nums", "onum"),
        ("slashed-zero", "zero"),
        ("ordinal", "ordn"),
        ("diagonal-fractions", "frac"),
        ("stacked-fractions", "afrc"),
    ] {
        assert_eq!(own("font-variant-numeric", value), [wanted]);
    }
    assert!(own("font-variant-numeric", "normal").is_empty());
    assert_eq!(own("font-variant-caps", "small-caps"), ["smcp"]);
    assert_eq!(own("font-variant-caps", "all-small-caps"), ["c2sc", "smcp"]);
    assert_eq!(
        own(
            "font-feature-settings",
            "\"ss01\", \"cv05\" 3, \"kern\" off, \"liga\" 1, \"calt\" on, \"ss01\" 1, \"toolong\""
        ),
        ["ss01", "cv05=3", "kern=0", "liga", "calt"],
        "each once"
    );
}

#[test]
fn small_capitals_are_told_apart() {
    let own = |value: &str| capitals(&styles(&[("font-variant-caps", value)]));
    assert_eq!(own("small-caps"), Capitals::Small);
    assert_eq!(own("all-small-caps"), Capitals::All);
    assert_eq!(own("titling-caps"), Capitals::None);
}

#[test]
fn letters_look_as_on_the_page() {
    gallery("letters", |own| {
        let text = |start: &str| {
            let all = own.all(&|own| own["type"] == "text" && words(own).starts_with(start));
            assert_eq!(all.len(), 1, "{start}: {:?}", own.names());
            all[0]
        };
        assert_eq!(text("ALL of This")["case"], "lower");
        assert_eq!(text("each word")["case"], "title");
        assert_eq!(text("Old")["features"], json!(["onum", "pnum"]));
        assert_eq!(
            text("To Avoid")["features"],
            json!(["afrc", "cv05=3", "kern=0", "ss01"])
        );
        assert_eq!(text("A weight")["weight"], 620);
        let runs = text("Half of it")["runs"].as_array().unwrap();
        assert_eq!((&runs[0]["fill"], runs.len()), (&json!("#11111180"), 3));
        // A link that only this site knows leads nowhere else.
        assert_eq!(
            (&runs[2]["fill"], &runs[2]["link"]),
            (&json!("#2D6BFFCC"), &Json::Null)
        );
        let small = text("All Small");
        assert_eq!(small["tracking"].as_f64(), Some(1.0));
        // Arial has small capitals of its own on Windows. Elsewhere the browser
        // makes them of large ones, and leaves spaces as wide as they are.
        let small_one = |words: &str| json!({"text": words, "size": 12.6, "case": "upper"});
        let made = json!([small_one("All"), {"text": " ", "size": 18}, small_one("Small")]);
        if cfg!(windows) {
            assert_eq!(small["features"], json!(["c2sc", "smcp"]));
        } else {
            assert_eq!(small["runs"], made);
        }
    });
}

#[test]
fn links_lead_out_of_the_page() {
    gallery("words", |own| {
        let all = own.all(&|own| own["type"] == "text" && words(own).starts_with("Small words"));
        let runs = all[0]["runs"].as_array().unwrap();
        let link = runs.iter().find(|own| own["text"] == "a link").unwrap();
        assert_eq!(link["link"], "https://zoba.dev/");
        let is = |words: &str, key: &str| {
            let run = runs.iter().find(|own| own["text"] == words);
            run.unwrap_or_else(|| panic!("no {words}"))[key].clone()
        };
        assert_eq!(is("some heavy", "weight"), 700);
        assert_eq!(is("leaning", "italic"), true);
        assert_eq!(is("underlined", "underline"), true);
        assert_eq!(is("struck", "strike"), true);
    });
}

proptest! {
    #![proptest_config(config(256))]

    #[test]
    fn parts_of_a_text_are_all_of_it(text in "[a-zA-Z é ]{0,24}") {
        let parts = split(&text, char::is_uppercase);
        let all: String = parts.iter().map(|(own, _)| *own).collect();
        prop_assert_eq!(&all, &text);
        for pair in parts.windows(2) {
            prop_assert!(pair[0].1 != pair[1].1);
        }
        for (own, is) in parts {
            prop_assert!(!own.is_empty() && own.chars().all(|own| own.is_uppercase() == is));
        }
    }
}
