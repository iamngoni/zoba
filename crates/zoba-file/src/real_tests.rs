//
//  Zoba
//  real_tests.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for numbers.

#![expect(clippy::float_cmp, reason = "rounding is meant to be exact")]

use proptest::prelude::*;

use super::*;
use crate::testing::config;

#[test]
fn refuses_what_a_file_cannot_hold() {
    for value in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 2.0e9, -2.0e9] {
        assert_eq!(Real::new(value), None, "{value}");
        assert_eq!(Real::fraction(value), None, "{value}");
    }
}

#[test]
fn clamps_worked_out_values() {
    assert_eq!(Real::clamped(f64::NAN), Real::ZERO);
    assert_eq!(Real::clamped(f64::INFINITY).get(), LIMIT);
    assert_eq!(Real::clamped(-5.0e12).get(), -LIMIT);
    assert_eq!(Real::clamped(1.23456).get(), 1.235);
}

#[test]
fn writes_whole_numbers_without_a_point() {
    assert_eq!(Real::from(16).to_json().to_string(), "16");
    assert_eq!(Real::new(-0.0).unwrap().to_json().to_string(), "0");
    assert_eq!(Real::new(0.5).unwrap().to_json().to_string(), "0.5");
    assert_eq!(Real::new(16.25).unwrap().to_string(), "16.25");
    assert!((Real::new(1.5).unwrap().to_f32() - 1.5).abs() < f32::EPSILON);
}

proptest! {
    #![proptest_config(config(512))]

    #[test]
    fn rounding_twice_changes_nothing(value in -1.0e8f64..1.0e8) {
        let once = Real::new(value).unwrap();
        prop_assert_eq!(Real::new(once.get()), Some(once));
        prop_assert!((once.get() - value).abs() <= 0.000_51);
    }

    #[test]
    fn survives_json(value in -1.0e8f64..1.0e8, part in 0.0f64..1.0) {
        for real in [Real::new(value).unwrap(), Real::fraction(part).unwrap()] {
            let text = real.to_json().to_string();
            let back: f64 = serde_json::from_str(&text).unwrap();
            prop_assert_eq!(back, real.get());
        }
    }
}
