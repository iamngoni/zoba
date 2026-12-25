//
//  Zoba
//  css_tests.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use proptest::prelude::*;
use zoba_file::testing;

use super::*;

#[test]
fn reads_lengths_fractions_and_angles() {
    assert_eq!(length("16px", 10.0), Some(16.0));
    assert_eq!(length(" 1.5rem ", 10.0), Some(24.0));
    assert_eq!(length("-0.02em", 50.0), Some(-1.0));
    assert_eq!(length("12pt", 10.0), Some(16.0));
    assert_eq!(length("7", 10.0), Some(7.0));
    assert_eq!(length("wide", 10.0), None);
    assert_eq!(length("infpx", 10.0), None);
    assert_eq!(fraction("35%"), Some(0.35));
    assert_eq!(fraction("0.35"), Some(0.35));
    assert_eq!(angle("0.25turn"), Some(90.0));
    assert_eq!(angle("100grad"), Some(90.0));
    assert_eq!(angle("45"), Some(45.0));
    assert!((angle("3.14159265rad").expect("an angle") - 180.0).abs() < 1e-3);
}

#[test]
fn splits_outside_brackets() {
    assert_eq!(
        split("rgba(0, 0, 0, .5) 10%, red", ','),
        ["rgba(0, 0, 0, .5) 10%", "red"]
    );
    assert_eq!(split("  a  b ", ' '), ["a", "b"]);
    assert_eq!(split("", ','), [] as [&str; 0]);
    assert_eq!(split("a) b", ' '), ["a)", "b"]);
}

#[test]
fn reads_shadows_borders_and_blurs() {
    let shadow = shadows("0 4px 16px -2px rgba(0, 0, 0, .1), inset 0 1px #fff").expect("shadows");
    assert_eq!(
        shadow,
        [
            json!({"effect": "shadow", "x": 0.0, "y": 1.0, "blur": 0.0, "spread": 0.0, "color": "#fff", "inner": true}),
            json!({"effect": "shadow", "x": 0.0, "y": 4.0, "blur": 16.0, "spread": -2.0, "color": "rgba(0, 0, 0, .1)"}),
        ],
        "the first in CSS is on top, so it comes last"
    );
    assert_eq!(shadows("none"), Some(Vec::new()));
    assert_eq!(shadows("4px"), None);
    assert_eq!(shadows("0 1px red blue"), None);
    assert_eq!(
        border("1px solid #ddd"),
        Some(json!({"width": 1.0, "paint": "#ddd"}))
    );
    assert_eq!(
        border("2px dashed rgb(1, 2, 3)"),
        Some(json!({"width": 2.0, "dash": [6, 4], "paint": "rgb(1, 2, 3)"}))
    );
    assert_eq!(
        border("dotted red"),
        Some(json!({"dash": [0.1, 4], "cap": "round", "paint": "red"}))
    );
    assert_eq!(border("1px solid"), None);
    assert_eq!(border("red blue"), None);
    assert_eq!(blur("blur(12px)"), Some(12.0));
    assert_eq!(blur("grayscale(1)"), None);
}

#[test]
fn reads_columns() {
    assert_eq!(
        columns("repeat(3, 1fr)"),
        Some(json!(["1fr", "1fr", "1fr"]))
    );
    assert_eq!(
        columns("200px auto minmax(0, 1fr) 2.5fr fill"),
        Some(json!([200.0, "hug", "1fr", "2.5fr", "1fr"]))
    );
    assert_eq!(columns("repeat(0, 1fr)"), None);
    assert_eq!(columns("wide"), None);
    assert_eq!(columns(""), None);
}

proptest! {
    #![proptest_config(testing::config(256))]

    #[test]
    fn nothing_written_here_can_crash_it(text in "[a-z0-9#%(), .-]{0,40}") {
        let _ = (shadows(&text), border(&text), columns(&text));
    }
}
