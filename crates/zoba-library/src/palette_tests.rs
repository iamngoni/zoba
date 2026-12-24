//
//  Zoba
//  palette_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for working out colours.

#![allow(clippy::unwrap_used, reason = "tests may be blunt")]

use proptest::prelude::*;
use zoba_file::testing::config;

use super::*;

fn color() -> impl Strategy<Value = Color> {
    any::<(u8, u8, u8)>().prop_map(|(r, g, b)| Color::rgb(r, g, b))
}

#[test]
fn a_tint_lies_between_the_two() {
    let (white, red) = (Color::WHITE, Color::rgb(200, 30, 30));
    assert_eq!(tinted(white, red, 0.0), white);
    assert_eq!(tinted(white, red, 1.0), red);
    let pale = tinted(white, red, 0.13);
    assert!(pale.r > pale.g && pale.g > 200, "{pale}");
}

#[test]
fn words_get_the_ink_that_reads_better() {
    let inks = [Color::rgb(250, 248, 240), Color::rgb(30, 20, 25)];
    assert_eq!(ink_on(Color::rgb(20, 60, 40), inks), inks[0]);
    assert_eq!(ink_on(Color::rgb(240, 220, 90), inks), inks[1]);
    // Neither of two greys will do.
    let greys = [Color::rgb(130, 130, 130), Color::rgb(110, 110, 110)];
    assert_eq!(ink_on(Color::rgb(120, 120, 120), greys), Color::BLACK);
}

proptest! {
    #![proptest_config(config(600))]

    #[test]
    fn a_readable_colour_keeps_its_hue(own in color(), ground in color(), least in 1.0..4.5_f64) {
        let new = readable(own, &[ground], least);
        prop_assert!(contrast(new, &[ground]) >= least);
        if contrast(own, &[ground]) >= least {
            prop_assert_eq!(new, own, "it was fine as it was");
        }
        let ([_, strong, hue], [_, still_strong, new_hue]) = (seen(own), seen(new));
        // Close to black and white there is no room for strong colours.
        if strong > 0.05 && still_strong > 0.05 {
            let apart = (hue - new_hue).rem_euclid(std::f32::consts::TAU);
            let apart = apart.min(std::f32::consts::TAU - apart);
            prop_assert!(apart < 0.7, "{own} became {new}: {apart}");
        }
    }

    #[test]
    fn ink_can_always_be_read(ground in color(), one in color(), other in color()) {
        let ink = ink_on(ground, [one, other]);
        prop_assert!(ground.contrast(ink) >= 4.5, "{} on {}", ink, ground);
    }
}
