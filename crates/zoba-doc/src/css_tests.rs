//
//  Zoba
//  css_tests.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use proptest::prelude::*;
use zoba_file::{Key, testing};

use super::*;

const SQUARE: (f64, f64) = (100.0, 100.0);

/// Numbers that are as good as equal, inside any JSON.
fn close(a: &Json, b: &Json) -> bool {
    match (a, b) {
        (Json::Number(a), Json::Number(b)) => {
            (a.as_f64().unwrap_or(f64::NAN) - b.as_f64().unwrap_or(f64::NAN)).abs() < 1e-6
        }
        (Json::Array(a), Json::Array(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|(a, b)| close(a, b))
        }
        (Json::Object(a), Json::Object(b)) => {
            a.len() == b.len()
                && a.iter()
                    .all(|(key, a)| b.get(key).is_some_and(|b| close(a, b)))
        }
        _ => a == b,
    }
}

#[track_caller]
fn gives(text: &str, size: (f64, f64), wanted: &Json) {
    let got = gradient(text, size).unwrap_or(Json::Null);
    assert!(close(&got, wanted), "{text}\n got {got}\nwant {wanted}");
    Key::Fill.read(&got).expect("a paint the file can hold");
}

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
fn reads_linear_gradients() {
    gives(
        "linear-gradient(#2F9E80, #17231F)",
        SQUARE,
        &json!({"paint": "linear", "from": [0.5, 0], "to": [0.5, 1], "stops": [["#2F9E80", 0], ["#17231F", 1]]}),
    );
    gives(
        "linear-gradient(135deg, #FFF 0%, rgba(0, 0, 0, 0.5) 25%, #000)",
        SQUARE,
        &json!({"paint": "linear", "from": [0, 0], "to": [1, 1], "stops": [["#FFF", 0], ["rgba(0, 0, 0, 0.5)", 0.25], ["#000", 1]]}),
    );
    gives(
        "linear-gradient(to right, red, lime, blue)",
        SQUARE,
        &json!({"paint": "linear", "from": [0, 0.5], "to": [1, 0.5], "stops": [["red", 0], ["lime", 0.5], ["blue", 1]]}),
    );
    gives(
        "linear-gradient(to left, red 20% 40%, blue)",
        SQUARE,
        &json!({"paint": "linear", "from": [1, 0.5], "to": [0, 0.5], "stops": [["red", 0.2], ["red", 0.4], ["blue", 1]]}),
    );
    gives(
        "linear-gradient(to top, red, 30%, blue)",
        SQUARE,
        &json!({"paint": "linear", "from": [0.5, 1], "to": [0.5, 0], "stops": [["red", 0], ["blue", 1]]}),
    );
}

#[test]
fn a_corner_takes_the_box_into_account() {
    // In CSS the middle colour of a corner gradient runs along the other
    // diagonal, whatever the shape.
    let gradient = gradient(
        "linear-gradient(to bottom right, red, blue)",
        (300.0, 100.0),
    )
    .expect("a gradient");
    let at = |key: &str, axis: usize| gradient[key][axis].as_f64().expect("a number");
    let along = (
        (at("to", 0) - at("from", 0)) * 300.0,
        (at("to", 1) - at("from", 1)) * 100.0,
    );
    assert!(
        (along.0 * 300.0 - along.1 * 100.0).abs() < 1e-6,
        "across the diagonal from top right to bottom left"
    );
    for (side, angle) in [
        ("top right", 45.0),
        ("bottom right", 135.0),
        ("bottom left", 225.0),
        ("top left", 315.0),
        ("bottom", 180.0),
    ] {
        assert!((toward(side, SQUARE) - angle).abs() < 1e-9, "{side}");
    }
}

#[test]
fn reads_radial_and_conic_gradients() {
    gives(
        "radial-gradient(red, blue)",
        SQUARE,
        &json!({"paint": "radial", "at": [0.5, 0.5], "size": [2f64.sqrt(), 2f64.sqrt()], "stops": [["red", 0], ["blue", 1]]}),
    );
    gives(
        "radial-gradient(circle closest-side at 25% 50%, red, blue)",
        (200.0, 100.0),
        &json!({"paint": "radial", "at": [0.25, 0.5], "size": [0.5, 1], "stops": [["red", 0], ["blue", 1]]}),
    );
    gives(
        "radial-gradient(circle farthest-side, red, blue)",
        (200.0, 100.0),
        &json!({"paint": "radial", "at": [0.5, 0.5], "size": [1, 2], "stops": [["red", 0], ["blue", 1]]}),
    );
    gives(
        "radial-gradient(50% 25% at top left, red, blue)",
        SQUARE,
        &json!({"paint": "radial", "at": [0, 0], "size": [1, 0.5], "stops": [["red", 0], ["blue", 1]]}),
    );
    gives(
        "radial-gradient(circle 20px at 50% 100%, red, blue)",
        SQUARE,
        &json!({"paint": "radial", "at": [0.5, 1], "size": [0.4, 0.4], "stops": [["red", 0], ["blue", 1]]}),
    );
    gives(
        "conic-gradient(from 90deg at 50% 25%, red, blue)",
        SQUARE,
        &json!({"paint": "angular", "at": [0.5, 0.25], "angle": 90, "stops": [["red", 0], ["blue", 1]]}),
    );
    gives(
        "conic-gradient(red, blue)",
        SQUARE,
        &json!({"paint": "angular", "at": [0.5, 0.5], "angle": 0, "stops": [["red", 0], ["blue", 1]]}),
    );
}

#[test]
fn leaves_alone_what_is_no_gradient() {
    for text in [
        "#FFF",
        "linear-gradient(",
        "linear-gradient()",
        "diamond-gradient(red, blue)",
        "linear-gradient(30%)",
    ] {
        assert_eq!(gradient(text, SQUARE), None, "{text}");
    }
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

#[test]
fn spreads_colours_that_have_no_place() {
    assert_eq!(spread(&[None, None, None]), [0.0, 0.5, 1.0]);
    assert_eq!(
        spread(&[Some(0.2), None, None, Some(0.8)]),
        [0.2, 0.4, 0.600_000_000_000_000_1, 0.8]
    );
    assert_eq!(
        spread(&[Some(0.5), Some(0.2)]),
        [0.5, 0.5],
        "places never go backwards"
    );
    assert_eq!(spread(&[None]), [0.0]);
    assert_eq!(spread(&[]), [] as [f64; 0]);
}

proptest! {
    #![proptest_config(testing::config(256))]

    #[test]
    fn a_gradient_reaches_every_corner(angle in -720.0f64..720.0, w in 1.0f64..2000.0, h in 1.0f64..2000.0) {
        let (from, to) = gradient_line(angle, (w, h));
        let along = ((to[0] - from[0]) * w, (to[1] - from[1]) * h);
        let length = along.0.hypot(along.1);
        // Every corner's place along the line is from 0 to 1, and some corner
        // is at each end.
        let places: Vec<f64> = [(0.0, 0.0), (w, 0.0), (0.0, h), (w, h)].iter().map(|(x, y)| ((x - from[0] * w) * along.0 + (y - from[1] * h) * along.1) / (length * length)).collect();
        let (least, most) = places.iter().fold((f64::MAX, f64::MIN), |(least, most), at| (least.min(*at), most.max(*at)));
        prop_assert!(least.abs() < 1e-6 && (most - 1.0).abs() < 1e-6, "{places:?}");
    }

    #[test]
    fn nothing_written_here_can_crash_it(text in "[a-z0-9#%(), .-]{0,40}") {
        gradient(&format!("linear-gradient({text})"), SQUARE);
        gradient(&format!("radial-gradient({text})"), SQUARE);
        gradient(&format!("conic-gradient({text})"), SQUARE);
        shadows(&text);
        border(&text);
        columns(&text);
    }
}
