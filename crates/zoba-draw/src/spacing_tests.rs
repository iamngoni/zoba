//
//  Zoba
//  spacing_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for the space between Apple's letters.

#![allow(clippy::unwrap_used, reason = "tests may be blunt")]

use proptest::prelude::*;
#[cfg(target_os = "macos")]
use zoba_doc::{TextStyle, Words};
use zoba_file::testing::config;

use super::*;
#[cfg(target_os = "macos")]
use crate::{Fonts, TextCache, Typesetter};

/// Some words, and how wide macOS itself draws them in its fonts, as a multiple
/// of their size.
#[cfg(target_os = "macos")]
const WORDS: &str = "Home cooking from Harare";
#[cfg(target_os = "macos")]
const MAC: [(&str, f32, f64); 12] = [
    ("system-ui", 9.0, 13.1406),
    ("system-ui", 12.0, 12.6953),
    ("system-ui", 14.5, 12.3789),
    ("system-ui", 17.0, 12.0859),
    ("system-ui", 20.0, 11.8015),
    ("system-ui", 28.0, 11.5225),
    ("system-ui", 64.0, 11.2764),
    ("ui-rounded", 13.0, 12.1304),
    ("ui-rounded", 40.0, 11.4155),
    ("ui-serif", 11.0, 13.1226),
    ("ui-serif", 17.0, 12.6929),
    ("ui-monospace", 17.0, 14.8359),
];

fn table(sizes: &[f32], spaces: &[i16]) -> Vec<u8> {
    let mut own = vec![0, 1, 0, 0, 0, 0, 0, 12, 0, 0, 0, 0];
    let count = u16::try_from(sizes.len()).unwrap();
    // Two ways, of which the second is the normal one.
    own.extend([0, 2]);
    own.extend(count.to_be_bytes());
    own.extend(36_u32.to_be_bytes());
    let spaced = 36 + count * 4;
    for (way, at) in [(-65_536_i32, spaced + count * 2), (0, spaced)] {
        own.extend(way.to_be_bytes());
        own.extend([1, 0]);
        own.extend(at.to_be_bytes());
    }
    for size in sizes {
        #[expect(clippy::cast_possible_truncation, reason = "a small number")]
        own.extend(((size * 65_536.0) as i32).to_be_bytes());
    }
    for space in spaces.iter().chain(&vec![99; sizes.len()]) {
        own.extend(space.to_be_bytes());
    }
    own
}

// Nobody else has these fonts.
#[cfg(target_os = "macos")]
#[test]
fn words_in_the_macs_fonts_are_as_wide_as_the_mac_draws_them() {
    let mut setter = Typesetter::new(Fonts::default(), TextCache::default());
    for (font, size, wanted) in MAC {
        let style = TextStyle {
            font: font.into(),
            size,
            ..TextStyle::default()
        };
        let set = setter.set(&Words::plain(WORDS.into(), style), None);
        let wide = f64::from(set.lines[0].width) / f64::from(size);
        assert!(
            (wide - wanted).abs() < 0.02,
            "{font} {size}: {wide} {wanted}"
        );
    }
}

#[test]
fn a_table_is_read_and_sizes_between_its_own_are_worked_out() {
    let own = Spacing::read(&table(&[10.0, 20.0, 40.0], &[100, -100, 0]), 1000.0).unwrap();
    let near = |size: f32, wanted: f32| {
        let is = own.share(size);
        assert!((is - wanted).abs() < 1e-4, "{size}: {is}");
    };
    near(10.0, 0.1);
    near(15.0, 0.0);
    near(20.0, -0.1);
    near(30.0, -0.05);
    // Beyond its ends it goes on as at the end.
    near(5.0, 0.1);
    near(80.0, 0.0);
    // Letters of 12 have theirs already.
    assert_eq!(own.at(12.0), 0.0);
    assert!((own.at(20.0) + 0.16 * 20.0).abs() < 1e-3);
}

#[test]
fn fonts_without_a_table_and_broken_ones_get_no_space() {
    assert_eq!(Spacing::default().at(17.0), 0.0);
    let whole = table(&[10.0, 20.0], &[5, 6]);
    for end in 0..whole.len() {
        // Whatever is missing, nothing goes wrong.
        let own = Spacing::read(&whole[..end], 1000.0);
        assert!(own.is_none_or(|own| own.0.len() == 2));
    }
    assert_eq!(Spacing::read(&table(&[20.0, 10.0], &[5, 6]), 1000.0), None);
}

proptest! {
    #![proptest_config(config(256))]

    #[test]
    fn any_bytes_can_be_read(bytes in prop::collection::vec(any::<u8>(), 0..80), size in 0.0_f32..500.0) {
        let own = Spacing::read(&bytes, 1000.0).unwrap_or_default();
        prop_assert!(own.at(size).is_finite());
    }

    #[test]
    fn a_size_between_two_gets_a_space_between_theirs(
        spaces in prop::collection::vec(-300_i16..300, 3),
        size in 10.0_f32..40.0,
    ) {
        let own = Spacing::read(&table(&[10.0, 20.0, 40.0], &spaces), 1000.0).unwrap();
        let share = own.share(size) * 1000.0;
        let least = f32::from(*spaces.iter().min().unwrap());
        let most = f32::from(*spaces.iter().max().unwrap());
        prop_assert!(share > least - 0.01 && share < most + 0.01);
    }
}
