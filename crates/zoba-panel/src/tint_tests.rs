//
//  Zoba
//  tint_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use proptest::prelude::*;
use zoba_file::testing::config;

use super::*;

fn color(words: &str) -> Color {
    words.parse().unwrap()
}

#[test]
fn colours_come_apart_the_way_people_think_of_them() {
    let tint = |words: &str| Tint::from(color(words));
    let near = |tint: Tint, (hue, strong, bright): (f64, f64, f64)| {
        let is_near = (tint.hue - hue).abs() < 0.6
            && (tint.strong - strong).abs() < 0.006
            && (tint.bright - bright).abs() < 0.006;
        assert!(is_near, "{tint:?}");
    };
    near(tint("#FF0000"), (0.0, 1.0, 1.0));
    near(tint("#00FF00"), (120.0, 1.0, 1.0));
    near(tint("#0000FF"), (240.0, 1.0, 1.0));
    near(tint("#174A34"), (154.1, 0.689, 0.29));
    near(tint("#808080"), (0.0, 0.0, 0.502));
    near(tint("#000000"), (0.0, 0.0, 0.0));
    assert!((tint("#17231F80").solid - 0.502).abs() < 0.001);
    assert_eq!(tint("#174A34").pure(), color("#00FF91"));
}

#[test]
fn what_a_colour_does_not_say_stays_as_it_was() {
    let green = Tint::from(color("#174A34"));
    let black = green.after(Color::BLACK);
    assert_eq!((black.hue, black.strong), (green.hue, green.strong));
    let grey = green.after(color("#808080"));
    assert_eq!((grey.hue, grey.strong), (green.hue, 0.0));
    let again = Tint {
        bright: green.bright,
        ..black
    };
    assert_eq!(Color::from(again), color("#174A34"));
}

#[test]
fn a_colour_of_the_same_family_is_as_solid_and_turns_round() {
    let base = color("#174A34CC");
    let own = kin(base, 40.0, 0.2);
    assert_eq!(own.a, 0xCC);
    assert!(own.luminance() > base.luminance());
    let (from, to) = (Tint::from(base).hue, Tint::from(own).hue);
    assert!(to > from + 10.0, "{from} to {to}");
    // Nothing turns white or black altogether.
    assert_ne!(kin(Color::WHITE, 0.0, 0.5), Color::WHITE);
    assert_ne!(kin(Color::BLACK, 0.0, -0.5), Color::BLACK);
}

proptest! {
    #![proptest_config(config(2_000))]

    #[test]
    fn every_colour_comes_back(r: u8, g: u8, b: u8, a: u8, hue in 0.0..360.0, strong in 0.0..1.0) {
        let own = Color { r, g, b, a };
        prop_assert_eq!(Color::from(Tint::from(own)), own);
        // Also from somewhere else.
        let before = Tint { hue, strong, bright: 0.5, solid: 1.0 };
        prop_assert_eq!(Color::from(before.after(own)), own);
    }
}
