//
//  Zoba
//  words_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for texts, and for boxes between their words.

use proptest::prelude::*;
use zoba_file::testing::config;

use super::*;
use crate::testing::{styles, turned, words as said};

fn runs(all: &[&str]) -> Vec<(String, JsonMap)> {
    let own = all.iter().enumerate();
    own.map(|(at, text)| {
        let mut style = JsonMap::new();
        style.insert("size".to_owned(), json!(at));
        ((*text).to_owned(), style)
    })
    .collect()
}

#[test]
fn spaces_at_both_ends_go() {
    let trimmed = |all: &[&str]| {
        let mut own = runs(all);
        let start = trim(&mut own);
        (
            start,
            own.into_iter().map(|(text, _)| text).collect::<Vec<_>>(),
        )
    };
    assert_eq!(
        trimmed(&["  A ", "b  "]),
        (2, vec!["A ".to_owned(), "b".to_owned()])
    );
    assert_eq!(trimmed(&[" ", " \t", "A", "  "]), (3, vec!["A".to_owned()]));
    assert_eq!(trimmed(&[" ", "\n"]), (2, vec![]));
    // One that holds words together is seen.
    assert_eq!(trimmed(&["\u{A0}A"]), (0, vec!["\u{A0}A".to_owned()]));
}

#[test]
fn what_nobody_sees_isnt_words() {
    for own in [' ', '\u{A0}', '\u{200B}', '\u{AD}', '\u{FEFF}'] {
        assert!(is_unseen(own), "{own:?}");
    }
    assert!(!is_unseen('.') && !is_unseen('\u{E001}'));
    assert!(is_sign('\u{E001}') && !is_sign('a'));
}

#[test]
fn spaces_are_kept_where_styles_say_so() {
    let keeps = |own: &str| keeps_spaces(&styles(&[("white-space-collapse", own)]));
    assert!(!keeps("collapse") && !keeps("") && keeps("preserve") && keeps("preserve-breaks"));
}

#[test]
fn signs_of_a_font_that_isnt_there_are_left_out() {
    let own = turned(
        "<style>@font-face{font-family:Nobodys;src:url(/nobodys.ttf)}</style>
         <p style='font:20px Nobodys;margin:20px'>Before \u{E001} and after</p>",
    );
    let text = own.all(&|own| own["type"] == "text");
    let all: Vec<String> = text.iter().map(|own| said(own)).collect();
    assert!(all.iter().all(|own| !own.contains('\u{E001}')), "{all:?}");
    assert!(all.concat().contains("Before") && all.concat().contains("after"));
    let notes = own.layers.notes.join("; ");
    assert!(notes.contains("signs of the font Nobodys"), "{notes}");
}

#[test]
fn fields_say_what_is_in_them() {
    let own = turned(
        "<style>input,select,textarea{display:block;font:16px Arial;margin:10px 20px;width:200px;color:#111}</style>
         <input value='Tariro' style='text-align:right'><input placeholder='Your name'>
         <input type=password value=secret><textarea>Two
lines</textarea><select><option>Harare<option selected>Bulawayo</select><input type=submit value=Send>",
    );
    assert_eq!(own.at("Tariro")["textAlign"], "right");
    assert_eq!(own.at("Your name")["lines"], 1);
    assert_eq!(said(own.at("••••••")), "••••••", "nobody gets to see it");
    assert_eq!(said(own.at("Two\nlines")), "Two\nlines");
    let chosen = own.at("Bulawayo");
    assert_eq!(chosen["type"], "text");
    assert_eq!(own.all(&|own| own["icon"] == "chevron-down").len(), 1);
    assert_eq!(own.at("Send")["textAlign"], "center");
}

proptest! {
    #![proptest_config(config(256))]

    #[test]
    fn runs_with_the_same_look_are_one(texts in proptest::collection::vec(("[a-z ]{0,6}", 0..3_u8), 0..12)) {
        let mut own = Joined::default();
        for (text, look) in &texts {
            let mut style = JsonMap::new();
            style.insert("size".to_owned(), json!(look));
            own.push(text, style);
        }
        let all: String = texts.iter().map(|(text, _)| text.as_str()).collect();
        let joined: String = own.runs.iter().map(|(text, _)| text.as_str()).collect();
        prop_assert_eq!(own.length, all.len());
        prop_assert_eq!(joined, all);
        for two in own.runs.windows(2) {
            prop_assert!(two[0].1 != two[1].1);
        }
    }

    #[test]
    fn trimming_takes_only_spaces(texts in proptest::collection::vec("[a ]{0,4}", 1..6)) {
        let all = texts.concat();
        let texts: Vec<&str> = texts.iter().map(String::as_str).collect();
        let mut own = runs(&texts);
        let start = trim(&mut own);
        let left: String = own.iter().map(|(text, _)| text.as_str()).collect();
        prop_assert_eq!(&left, all.trim());
        prop_assert_eq!(all.len() - all.trim_start().len(), start);
    }
}
