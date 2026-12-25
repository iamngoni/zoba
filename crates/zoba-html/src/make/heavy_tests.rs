//
//  Zoba
//  heavy_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for how heavy the letters of another font are.

use proptest::prelude::*;
use zoba_file::testing::config;

use super::*;
use crate::testing::{gallery, near, styles};

#[test]
fn lines_are_as_thick_as_they_look() {
    // Upright lines four wide, twelve apart.
    let bars = |x: usize, _: usize| if x % 12 >= 4 && x % 12 < 8 { 1.0 } else { 0.0 };
    let own = thickness(120, 0..20, bars).unwrap();
    assert!((own - 4.0).abs() < 1e-9, "{own}");
    // Two that are half as dark look half as wide.
    let soft = |x: usize, _: usize| match x % 12 {
        4..8 => 1.0,
        3 | 8 => 0.5,
        _ => 0.0,
    };
    assert!((thickness(120, 0..20, soft).unwrap() - 5.0).abs() < 1e-9);
    assert_eq!(thickness(120, 0..20, |_, _| 0.0), None);
}

#[test]
fn a_weight_follows_from_how_thick_lines_are() {
    // Lines are 4 thick at 400, and 5 at 500.
    let own = |wanted: f64| weight(400.0, wanted, 4.0, 5.0);
    assert_eq!(own(4.1), None, "nobody sees that");
    assert_eq!(own(4.5), Some(450.0));
    assert_eq!(own(3.0), Some(300.0));
    assert_eq!(own(40.0), Some(700.0), "no further than that");
    assert_eq!(own(0.1), Some(200.0));
    assert_eq!(weight(400.0, 4.5, 4.0, 4.0), None, "a family of one weight");
    // They were 3.2 thick at 300, so 3 is a little lighter.
    let own = nearer((400.0, 4.0), (300.0, 3.2), 3.0).unwrap();
    assert!(near(own, 280.0), "{own}");
    assert_eq!(
        nearer((400.0, 4.0), (300.0, 3.9), 3.0),
        None,
        "only a guess"
    );
    assert_eq!(nearer((400.0, 4.0), (300.0, 4.0), 3.0), None);
}

#[test]
fn an_axis_wins_over_a_weight() {
    let own = |set: &str| {
        cut_of(&styles(&[
            ("font-family", "Inter"),
            ("font-weight", "400"),
            ("font-style", "italic"),
            ("font-variation-settings", set),
        ]))
    };
    assert_eq!(own("normal"), ["Inter", "400", "italic"]);
    assert_eq!(own("\"opsz\" 20, \"wght\" 620"), ["Inter", "620", "italic"]);
}

#[test]
fn a_font_that_stands_in_is_as_heavy_as_the_real_one() {
    // The font of this page is Inter Light by another name.
    gallery("standin", |own| {
        let texts = own.all(&|own| own["type"] == "text");
        assert_eq!(texts.len(), 4);
        for text in texts {
            assert_eq!(text["font"], "Inter");
            let weight = text["weight"].as_f64().unwrap();
            assert!((290.0..=320.0).contains(&weight), "{weight}");
        }
        assert_eq!(
            own.layers.notes,
            ["the font Nobodys, which Zoba doesn't have: Inter stands in"]
        );
    });
}

proptest! {
    #![proptest_config(config(256))]

    #[test]
    fn a_weight_is_one_that_fonts_have(
        usual in 1..=9_u32, wanted in 0.1..30.0, thick in 0.5..20.0, more in -1.0..6.0,
    ) {
        let usual = f64::from(usual * 100);
        if let Some(own) = weight(usual, wanted, thick, thick + more) {
            prop_assert!((100.0..=900.0).contains(&own) && near(own % 10.0, 0.0));
            prop_assert!((own >= usual) == (wanted >= thick) || near(own, usual));
        }
    }
}
