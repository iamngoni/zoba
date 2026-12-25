//
//  Zoba
//  color_tests.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for colours.

use proptest::prelude::*;

use super::*;
use crate::testing::config;

#[test]
fn takes_any_css_colour_and_writes_hex() {
    for (text, hex) in [
        ("#2f9e80", "#2F9E80"),
        ("#fff", "#FFFFFF"),
        ("#0000001A", "#0000001A"),
        ("white", "#FFFFFF"),
        ("transparent", "#00000000"),
        ("rgb(47, 158, 128)", "#2F9E80"),
        ("rgba(0,0,0,.5)", "#00000080"),
        ("hsl(0 100% 50%)", "#FF0000"),
    ] {
        assert_eq!(text.parse::<Color>().unwrap().to_string(), hex, "{text}");
    }
    assert!("oklch(0.7 0.1 160)".parse::<Color>().is_ok());
    assert!(
        "$accent"
            .parse::<Color>()
            .unwrap_err()
            .to_string()
            .contains("#2F9E80")
    );
}

#[test]
fn words_are_only_taken_for_a_colour_when_css_would() {
    for word in ["B612", "Cafe", "FACE", "fade", "decade", "2026", " bad "] {
        assert_eq!(Color::guess(word), None, "{word}");
        assert!(word.parse::<Color>().is_ok(), "{word}, asked for a colour");
    }
    for word in ["#B612", "gold", "rgb(1 2 3)", " #fff "] {
        assert_eq!(Color::guess(word), word.parse().ok(), "{word}");
        assert!(Color::guess(word).is_some(), "{word}");
    }
    assert_eq!(Color::guess("Newsreader"), None);
    assert_eq!(Color::guess(""), None);
}

#[test]
fn measures_contrast_as_wcag_does() {
    assert!((Color::BLACK.contrast(Color::WHITE) - 21.0).abs() < 0.001);
    assert!((Color::WHITE.contrast(Color::WHITE) - 1.0).abs() < 0.001);
    let grey: Color = "#767676".parse().unwrap();
    assert!((grey.contrast(Color::WHITE) - 4.54).abs() < 0.01);
}

#[test]
fn lays_one_colour_over_another() {
    let half = Color::BLACK.with_alpha(128);
    assert_eq!(half.over(Color::WHITE), Color::rgb(127, 127, 127));
    assert_eq!(Color::CLEAR.over(Color::CLEAR), Color::CLEAR);
    assert_eq!(Color::WHITE.over(Color::BLACK), Color::WHITE);
    assert!((half.alpha() - 0.502).abs() < 0.001);
}

proptest! {
    #![proptest_config(config(256))]

    #[test]
    fn survives_text(r: u8, g: u8, b: u8, a: u8) {
        let color = Color { r, g, b, a };
        prop_assert_eq!(color.to_string().parse::<Color>().unwrap(), color);
        prop_assert_eq!(format!("{color:?}"), color.to_string());
    }

    #[test]
    fn hex_is_only_guessed_with_its_sign(digits in "[0-9a-fA-F]{1,9}") {
        prop_assert_eq!(Color::guess(&digits), None);
        let signed = format!("#{digits}");
        prop_assert_eq!(Color::guess(&signed), signed.parse().ok());
    }
}
