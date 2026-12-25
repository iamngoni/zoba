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

#[test]
fn takes_colours_in_other_spaces() {
    for (text, hex) in [
        ("color(srgb 1 0.5 0)", "#FF8000"),
        ("color(srgb 100% 50% 0% / 50%)", "#FF800080"),
        ("color(srgb-linear 1 0.2140 none)", "#FF7F00"),
        // As Chrome 159 draws them.
        ("color(display-p3 1 1 1)", "#FFFFFF"),
        ("color(display-p3 0.4 0.6 0.2)", "#559B17"),
        ("color(a98-rgb 0.2 0.7 0.4)", "#00B461"),
        ("color(rec2020 0.3 0.6 0.2)", "#00AA2A"),
        ("color(rec2020 1 1 1 / 0.2)", "#FFFFFF33"),
        ("color(xyz-d65 0.4 0.5 0.3)", "#A5C686"),
    ] {
        let color = text.parse::<Color>().unwrap();
        let wanted = hex.parse::<Color>().unwrap();
        let apart = |a: u8, b: u8| a.abs_diff(b) <= 1;
        assert!(
            apart(color.r, wanted.r) && apart(color.g, wanted.g) && apart(color.b, wanted.b),
            "{text} is {color}, not {hex}"
        );
        assert_eq!(color.a, wanted.a, "{text}");
    }
    for text in [
        "color(srgb 1 1)",
        "color(nowhere 1 1 1)",
        "color(srgb a b c)",
        "color(",
    ] {
        assert!(text.parse::<Color>().is_err(), "{text}");
    }
}

#[test]
fn colours_turn_into_others() {
    let mix = |from: &str, to: &str, share, mix| {
        let read = |text: &str| text.parse::<Color>().unwrap();
        read(from).toward(read(to), share, mix).to_string()
    };
    assert_eq!(mix("#000", "#FFF", 0.5, Mix::Srgb), "#808080");
    assert_eq!(mix("#000", "#FFF", 0.5, Mix::Linear), "#BCBCBC");
    assert_eq!(mix("#000", "#FFF", 0.5, Mix::Oklab), "#636363");
    // Blue to yellow goes through grey, or around the wheel. These are what
    // Chrome 159 makes of `color-mix()`.
    assert_eq!(mix("#00F", "#FF0", 0.5, Mix::Oklab), "#6CABC7");
    assert_eq!(mix("#00F", "#FF0", 0.5, Mix::Oklch), "#00CFBD");
    assert_eq!(mix("#C8371B", "#2F9E80", 0.25, Mix::Oklab), "#B25D3B");
    // What can't be seen gives no colour.
    assert_eq!(mix("#FF0000", "#0000FF00", 0.5, Mix::Srgb), "#FF000080");
    assert_eq!(mix("#FF000000", "#0000FF00", 0.5, Mix::Oklab), "#00000000");
    // A grey takes the hue of the other.
    assert_eq!(mix("#FFFFFF", "#C8371B", 0.5, Mix::Oklch), "#ECA190");
}

proptest! {
    #![proptest_config(config(256))]

    #[test]
    fn mixing_starts_and_ends_where_it_should(from: [u8; 4], to: [u8; 4], at in 0usize..4) {
        let own = |[r, g, b, a]: [u8; 4]| Color { r, g, b, a };
        let mix = [Mix::Srgb, Mix::Linear, Mix::Oklab, Mix::Oklch][at];
        let (from, to) = (own(from), own(to));
        for (share, wanted) in [(0.0, from), (1.0, to)] {
            let mixed = from.toward(to, share, mix);
            if wanted.a == 0 {
                prop_assert_eq!(mixed.a, 0);
                continue;
            }
            for (a, b) in [(mixed.r, wanted.r), (mixed.g, wanted.g), (mixed.b, wanted.b), (mixed.a, wanted.a)] {
                prop_assert!(a.abs_diff(b) <= 2, "{} isn't {}", mixed, wanted);
            }
        }
    }
}
