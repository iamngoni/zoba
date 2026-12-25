//
//  Zoba
//  spread_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for how far apart letters stand.

use proptest::prelude::*;
use zoba_file::testing::config;

use super::*;
use crate::{
    testing::{styles, text},
    tree::Kid,
};

fn look(is_there: bool, samples: &[(&str, f64)]) -> Look {
    let mut own = Look {
        size: 20.0,
        is_there,
        ..Look::default()
    };
    for (words, wide) in samples {
        let Kid::Text(text) = text(words, [0.0, 0.0, *wide, 20.0], &[]) else {
            panic!("a text");
        };
        own.take(&text);
    }
    own
}

#[test]
fn letters_of_another_font_stand_as_far_apart_as_it_takes() {
    // Ten letters that are ten units narrower than on the page.
    let own = look(false, &[("Ten and up", 110.0)]);
    let more = own.spread(100.0).unwrap();
    assert!((more - 1.0).abs() < 1e-9, "{more}");
    let less = own.spread(120.0).unwrap();
    assert!((less + 1.0).abs() < 1e-9, "{less}");
    // Not so far that nobody could read them.
    assert!((own.spread(10.0).unwrap() - 1.6).abs() < 1e-9);
    assert_eq!(own.spread(110.0), None);
    assert_eq!(look(false, &[]).spread(100.0), None);
}

#[test]
fn the_font_of_the_page_stays_as_it_is() {
    let own = look(true, &[("Ten and up", 100.0)]);
    assert_eq!(own.spread(101.0), None, "nobody rounds alike");
    assert!(own.spread(105.0).is_some(), "it isn't that one");
}

#[test]
fn only_words_in_the_font_itself_tell_how_wide_it_is() {
    assert_eq!(
        look(false, &[("こんにちは", 80.0), ("★★★", 60.0)]).letters,
        0
    );
    let count = |own: &str| {
        let Kid::Text(text) = text(own, [0.0; 4], &[]) else {
            panic!("a text");
        };
        usual(&text)
    };
    assert_eq!(count("Zoë €5 ★ 日本"), 5);
    let odd = [
        ("text-align", "justify"),
        ("font-variant-caps", "small-caps"),
    ];
    for one in odd {
        let mut own = look(false, &[]);
        let Kid::Text(text) = text("Words", [0.0, 0.0, 50.0, 20.0], &[one]) else {
            panic!("a text");
        };
        own.take(&text);
        assert_eq!(own.letters, 0, "{one:?}");
    }
    // Enough is enough.
    let long = "Many words ".repeat(500);
    let many = look(false, &[(&long, 9_000.0), ("One more", 80.0)]);
    assert_eq!(many.samples.len(), 1);
}

#[test]
fn whatever_makes_letters_wider_is_another_voice() {
    let usual = [
        ("font-size", "16px"),
        ("font-weight", "400"),
        ("letter-spacing", "normal"),
        ("font-feature-settings", "normal"),
        ("color", "rgb(0, 0, 0)"),
    ];
    let with = |other: (&str, &str)| {
        let own = usual.map(|own| if own.0 == other.0 { other } else { own });
        voice(&styles(&own))
    };
    let plain = with(usual[0]);
    for other in [
        ("font-size", "17px"),
        ("font-weight", "500"),
        ("letter-spacing", "1px"),
        ("font-feature-settings", "\"ss01\""),
    ] {
        assert_ne!(with(other), plain, "{other:?}");
    }
    assert_eq!(with(("color", "rgb(255, 0, 0)")), plain);
}

proptest! {
    #![proptest_config(config(256))]

    #[test]
    fn words_come_out_as_wide_as_they_were(width in 60.0..140.0_f64, wanted in 90.0..110.0_f64) {
        let own = look(false, &[("Ten and up", wanted)]);
        let more = own.spread(width).unwrap_or(0.0);
        let all = more.mul_add(10.0, width);
        // As close as it may get.
        let most = MOST * 20.0 * 10.0;
        let left = ((wanted - width).abs() - most).max(LEAST * 20.0 * 10.0);
        prop_assert!((all - wanted).abs() <= left + 1e-9, "{all}, not {wanted}");
    }
}
