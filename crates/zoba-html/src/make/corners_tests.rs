//
//  Zoba
//  corners_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for corners.

use proptest::prelude::*;
use zoba_file::testing::config;

use super::*;
use crate::testing::{studio, styles};

const BOX: Rect = Rect {
    x: 0.0,
    y: 0.0,
    w: 100.0,
    h: 60.0,
};

/// The corners that styles give a box, from the top left one on.
fn corners(own: [&str; 4], rect: &Rect) -> Corners {
    let [a, b, c, d] = own;
    let own = styles(&[
        ("border-top-left-radius", a),
        ("border-top-right-radius", b),
        ("border-bottom-right-radius", c),
        ("border-bottom-left-radius", d),
    ]);
    Corners::of(&own, rect)
}

#[test]
fn corners_are_as_round_as_browsers_make_them() {
    let json = |own: [&str; 4]| corners(own, &BOX).json(&BOX, 1.0);
    assert_eq!(json(["0px"; 4]), None);
    assert_eq!(json(["8px"; 4]), Some(json!(8)));
    assert_eq!(
        json(["8px", "8px", "0px", "0px"]),
        Some(json!([8, 8, 0, 0]))
    );
    // Two that have no room beside each other get smaller together.
    assert_eq!(
        json(["90px", "30px", "0px", "0px"]),
        Some(json!([60, 20, 0, 0]))
    );
    assert_eq!(json(["9999px"; 4]), Some(number(ROUND)));
    assert_eq!(json(["12px 0px"; 4]), None, "gone along one side is gone");
    let own = corners(["8px"; 4], &BOX);
    assert_eq!(own.json(&BOX, 1.5), Some(json!(12)), "larger with the box");
}

#[test]
fn some_corners_are_not_round() {
    let half = corners(["50%"; 4], &BOX);
    assert!(half.is_oval() && half.is_ellipse(&BOX));
    let square = Rect::new(0.0, 0.0, 60.0, 60.0);
    let round = corners(["50%"; 4], &square);
    assert!(!round.is_oval() && round.is_ellipse(&square));
    assert_eq!(round.json(&square, 1.0), Some(number(ROUND)));
    let odd = corners(["40px 10px", "0px", "0px", "0px"], &BOX);
    assert!(odd.is_oval() && !odd.is_ellipse(&BOX) && !odd.is_sharp());
    assert_eq!(
        odd.outline((100.0, 60.0)),
        "M0 10A40 10 0 0 1 40 0L100 0L100 60L0 60Z"
    );
    assert!((odd.least()).abs() < 1e-9);
    assert!((half.least() - 30.0).abs() < 1e-9);
}

#[test]
fn corners_grow_with_what_is_around_a_box() {
    let own = corners(["8px", "0px", "8px", "0px"], &BOX);
    let json = |own: Corners| own.json(&BOX, 1.0);
    assert_eq!(
        json(own.grown(4.0)),
        Some(json!([12, 0, 12, 0])),
        "sharp ones stay sharp"
    );
    assert_eq!(json(own.grown(-10.0)), None);
    let inside = own.inside([8.0; 4]);
    assert_eq!(
        inside,
        Corners::default(),
        "a wide border leaves nothing of them"
    );
    let own = corners(["20px"; 4], &BOX).inside([2.0, 4.0, 6.0, 8.0]);
    assert_eq!(
        own.0,
        [(12.0, 18.0), (16.0, 18.0), (16.0, 14.0), (12.0, 14.0)]
    );
}

#[test]
fn a_line_goes_along_some_sides() {
    let own = corners(["10px"; 4], &BOX);
    // The top of a line 4 wide: from halfway around one corner to halfway
    // around the next.
    assert_eq!(
        own.along((100.0, 60.0), 4.0, 0, 1),
        "M4.343 4.343A8 8 0 0 1 10 2L90 2A8 8 0 0 1 95.657 4.343"
    );
    let sides = own.along((100.0, 60.0), 4.0, 1, 3);
    assert_eq!(sides.matches('L').count(), 3);
    assert!(sides.ends_with("4.343 4.343"), "{sides}");
}

fn length() -> impl Strategy<Value = String> {
    prop_oneof![
        (0..140_u32).prop_map(|own| format!("{own}px")),
        (0..90_u32).prop_map(|own| format!("{own}%")),
        (0..90_u32, 0..90_u32).prop_map(|(a, b)| format!("{a}px {b}%")),
    ]
}

proptest! {
    #![proptest_config(config(128))]

    #[test]
    fn corners_never_have_more_room_than_there_is(
        own in [length(), length(), length(), length()],
        w in 1.0..300.0,
        h in 1.0..300.0,
    ) {
        let rect = Rect::new(0.0, 0.0, w, h);
        let own = corners(own.each_ref().map(String::as_str), &rect);
        let [a, b, c, d] = own.0;
        prop_assert!(a.0 + b.0 <= w + 1e-6 && c.0 + d.0 <= w + 1e-6);
        prop_assert!(a.1 + d.1 <= h + 1e-6 && b.1 + c.1 <= h + 1e-6);
        // Their outline reaches exactly to the sides of the box.
        let bounds = studio().outline(&own.outline((w, h))).unwrap();
        let near = |a: f64, b: f64| (a - b).abs() < 0.02;
        prop_assert!(
            near(bounds.x, 0.0) && near(bounds.y, 0.0) && near(bounds.w, w) && near(bounds.h, h),
            "{bounds:?} for {w} by {h}"
        );
    }
}
