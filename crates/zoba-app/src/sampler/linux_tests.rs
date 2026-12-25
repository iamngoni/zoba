//
//  Zoba
//  linux_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for colours the desktop picked.

use proptest::{prelude::*, test_runner::RngSeed};

use super::*;

proptest! {
    #![proptest_config(ProptestConfig { cases: 128, rng_seed: RngSeed::Fixed(25), ..ProptestConfig::default() })]

    #[test]
    fn a_colour_is_the_one_on_the_screen(r in any::<u8>(), g in any::<u8>(), b in any::<u8>()) {
        let part = |own: u8| f64::from(own) / 255.0;
        prop_assert_eq!(color(&Picked::new(part(r), part(g), part(b))), Color::rgb(r, g, b));
    }

    #[test]
    fn whatever_a_desktop_says_is_a_colour(r in any::<f64>(), g in any::<f64>(), b in any::<f64>()) {
        color(&Picked::new(r, g, b));
    }
}

#[test]
fn nothing_is_offered_before_the_desktop_was_asked() {
    assert!(!is_there());
}
