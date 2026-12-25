//
//  Zoba
//  gradient_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for CSS gradients.

use proptest::prelude::*;
use zoba_file::{Key, testing};

use super::*;

const SQUARE: (f64, f64) = (100.0, 100.0);
const WIDE: (f64, f64) = (200.0, 80.0);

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
        assert!(
            (toward(&side.split(' ').collect::<Vec<_>>(), SQUARE) - angle).abs() < 1e-9,
            "{side}"
        );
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
    // A first colour with a place isn't a gradient of that size.
    gives(
        "radial-gradient(#333 5px, transparent 5px)",
        (30.0, 40.0),
        &json!({"paint": "radial", "at": [0.5, 0.5], "size": [2f64.sqrt(), 2f64.sqrt()],
            "stops": [["#333", 5.0 / (15.0 * 2f64.sqrt())], ["transparent", 5.0 / (15.0 * 2f64.sqrt())]]}),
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
fn reads_what_was_written_before_there_was_a_standard() {
    for (old, new) in [
        (
            "linear-gradient(top, red, blue)",
            "linear-gradient(to bottom, red, blue)",
        ),
        (
            "linear-gradient(right, red, blue)",
            "linear-gradient(to left, red, blue)",
        ),
        (
            "linear-gradient(90deg, red, blue)",
            "linear-gradient(0deg, red, blue)",
        ),
        (
            "linear-gradient(0, red, blue)",
            "linear-gradient(90deg, red, blue)",
        ),
        ("linear-gradient(red, blue)", "linear-gradient(red, blue)"),
        (
            "repeating-linear-gradient(-45deg, red, blue 20%)",
            "repeating-linear-gradient(135deg, red, blue 20%)",
        ),
        (
            "radial-gradient(center, red, blue)",
            "radial-gradient(red, blue)",
        ),
        (
            "radial-gradient(left top, circle contain, red, blue)",
            "radial-gradient(circle closest-side at left top, red, blue)",
        ),
        (
            "radial-gradient(30% 40%, 50px 20px, red, blue)",
            "radial-gradient(50px 20px at 30% 40%, red, blue)",
        ),
        (
            "radial-gradient(ellipse cover, red, blue)",
            "radial-gradient(farthest-corner, red, blue)",
        ),
        (
            "radial-gradient(red 10%, blue)",
            "radial-gradient(red 10%, blue)",
        ),
    ] {
        let (got, wanted) = (
            gradient(&format!("-webkit-{old}"), WIDE),
            gradient(new, WIDE),
        );
        let (got, wanted) = (got.unwrap(), wanted.unwrap());
        assert!(close(&got, &wanted), "{old}: {got}, not {wanted}");
    }
    // One from a corner goes right to the other.
    gives(
        "-webkit-linear-gradient(left top, red, blue)",
        WIDE,
        &json!({"paint": "linear", "from": [0, 0], "to": [1, 1], "stops": [["red", 0], ["blue", 1]]}),
    );
}

#[test]
fn a_gradient_with_something_that_is_no_colour_is_none() {
    for text in [
        "linear-gradient(red, nonsense)",
        "radial-gradient(center, red, blue)",
        "-webkit-gradient(linear, 0% 0%, 0% 100%, from(red), to(blue))",
    ] {
        assert_eq!(gradient(text, SQUARE), None, "{text}");
    }
    assert!(gradient("linear-gradient($ink, var(--paper) 50%)", SQUARE).is_some());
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

#[test]
fn places_can_be_in_pixels() {
    gives(
        "linear-gradient(90deg, red 20px, blue 100px)",
        (200.0, 100.0),
        &json!({"paint": "linear", "from": [0, 0.5], "to": [1, 0.5], "stops": [["red", 0.1], ["blue", 0.5]]}),
    );
    gives(
        "linear-gradient(red 0, blue calc(100% - 25px))",
        SQUARE,
        &json!({"paint": "linear", "from": [0.5, 0], "to": [0.5, 1], "stops": [["red", 0], ["blue", 0.75]]}),
    );
    gives(
        "radial-gradient(circle at 10px calc(50% + 10px), red 5px, blue 10px)",
        SQUARE,
        // The farthest corner is the top right one.
        &json!({"paint": "radial", "at": [0.1, 0.6], "size": [2.0 * 0.9f64.hypot(0.6), 2.0 * 0.9f64.hypot(0.6)],
            "stops": [["red", 0.05 / 0.9f64.hypot(0.6)], ["blue", 0.1 / 0.9f64.hypot(0.6)]]}),
    );
    gives(
        "conic-gradient(red 90deg, blue 0.5turn 75%)",
        SQUARE,
        &json!({"paint": "angular", "at": [0.5, 0.5], "angle": 0, "stops": [["red", 0.25], ["blue", 0.5], ["blue", 0.75]]}),
    );
}

#[test]
fn colours_beyond_the_ends_are_cut_off() {
    gives(
        "linear-gradient(90deg, #000000 -50px, #FFFFFF 150px)",
        SQUARE,
        &json!({"paint": "linear", "from": [0, 0.5], "to": [1, 0.5], "stops": [["#404040", 0], ["#BFBFBF", 1]]}),
    );
    gives(
        "linear-gradient(90deg, #000000 120%, #FFFFFF 150%)",
        SQUARE,
        &json!({"paint": "linear", "from": [0, 0.5], "to": [1, 0.5], "stops": [["#000000", 0], ["#000000", 1]]}),
    );
    gives(
        "linear-gradient(90deg, $ink -50%, $paper 100%)",
        SQUARE,
        &json!({"paint": "linear", "from": [0, 0.5], "to": [1, 0.5], "stops": [["$ink", -0.5], ["$paper", 1]]}),
    );
}

#[test]
fn gradients_repeat_until_the_end() {
    gives(
        "repeating-linear-gradient(90deg, #000000 0 10px, #FFFFFF 10px 40px)",
        SQUARE,
        &json!({"paint": "linear", "from": [0, 0.5], "to": [1, 0.5], "stops": [
            ["#000000", 0], ["#000000", 0.1], ["#FFFFFF", 0.1], ["#FFFFFF", 0.4],
            ["#000000", 0.4], ["#000000", 0.5], ["#FFFFFF", 0.5], ["#FFFFFF", 0.8],
            ["#000000", 0.8], ["#000000", 0.9], ["#FFFFFF", 0.9], ["#FFFFFF", 1],
        ]}),
    );
    // One that starts later goes on before it, too.
    let own = gradient(
        "repeating-linear-gradient(90deg, #000000 25px, #FFFFFF 75px)",
        SQUARE,
    )
    .unwrap();
    let stops = own["stops"].as_array().unwrap();
    assert_eq!(stops[0], json!(["#808080", 0.0]), "{own}");
    assert_eq!(stops.last().unwrap(), &json!(["#808080", 1.0]), "{own}");
    // One with nothing to repeat stays as it is, and so does one with too much.
    let plain = |text: &str| gradient(text, SQUARE).unwrap()["stops"].clone();
    assert_eq!(
        plain("repeating-linear-gradient(red, red)"),
        json!([["red", 0.0], ["red", 1.0]])
    );
    assert_eq!(
        plain("repeating-linear-gradient(red 0, blue 0.01px)")[2],
        json!(["blue", 1.0])
    );
}

#[test]
fn colours_blend_as_the_gradient_says() {
    let stops = |text: &str| {
        let own = gradient(text, SQUARE).unwrap();
        Key::Fill.read(&own).expect("a paint the file can hold");
        own["stops"].as_array().unwrap().clone()
    };
    assert_eq!(stops("linear-gradient(in srgb, #000, #FFF)").len(), 2);
    let blended = stops("linear-gradient(to right in oklab, #0000FF, #FFFF00)");
    assert_eq!(blended.len(), 8);
    assert_eq!(blended[0], json!(["#0000FF", 0.0]));
    // Three sevenths of the way, as `color-mix()` has it.
    let own: Color = blended[3][0].as_str().unwrap().parse().unwrap();
    let wanted = Color::rgb(0, 0, 255).toward(Color::rgb(255, 255, 0), 3.0 / 7.0, Mix::Oklab);
    assert_eq!(own, wanted);
    assert_eq!(
        stops("linear-gradient(90deg in oklch longer hue, #F00, #00F)").len(),
        8
    );
    assert_eq!(
        stops("radial-gradient(in srgb-linear, #F00, #00F)").len(),
        8
    );
    // New ways to write colours blend as they look on their own.
    assert_eq!(stops("linear-gradient(oklch(0.7 0.1 200), #FFF)").len(), 8);
    assert_eq!(
        stops("linear-gradient(in srgb, oklch(0.7 0.1 200), #FFF)").len(),
        2
    );
    // The same colour twice, or nothing between them, needs none.
    assert_eq!(
        stops("linear-gradient(in oklab, #F00 0%, #F00 50%, #00F 50%)").len(),
        3
    );
    // Variables stay what they are.
    assert_eq!(stops("linear-gradient(in oklab, $ink, $paper)").len(), 2);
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
        for kind in ["linear", "radial", "conic", "repeating-linear", "repeating-radial"] {
            let own = gradient(&format!("{kind}-gradient({text})"), SQUARE);
            let _ = own.map(|own| Key::Fill.read(&own));
        }
    }

    #[test]
    fn places_go_from_start_to_end(places in proptest::collection::vec(-1.0f64..2.0, 2..5), kind in 0usize..2) {
        let kind = ["linear", "repeating-linear"][kind];
        let mut colors = ["#FF0000", "#00FF00", "#0000FF", "#000000", "#FFFFFF"].iter();
        let stops: Vec<String> = places.iter().filter_map(|at| Some(format!("{} {}%", colors.next()?, at * 100.0))).collect();
        let own = gradient(&format!("{kind}-gradient({})", stops.join(", ")), SQUARE).unwrap();
        let stops = own["stops"].as_array().unwrap();
        let at: Vec<f64> = stops.iter().map(|own| own[1].as_f64().unwrap()).collect();
        prop_assert!(at.windows(2).all(|two| two[0] <= two[1] + 1e-9), "{:?}", at);
        prop_assert!(at.iter().all(|own| (-1e-9..=1.0 + 1e-9).contains(own)), "{:?}", at);
    }
}
