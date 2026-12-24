//
//  Zoba
//  line_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for path data.

#![allow(clippy::unwrap_used, reason = "tests may be blunt")]

use proptest::prelude::*;
use skia_safe::{RRect, Rect};

use super::*;

fn again(path: &str) -> String {
    data(&Path::from_svg(path).unwrap(), Fine::Very)
}

#[test]
fn lines_are_short() {
    assert_eq!(again("M0 0L10 0L10 10L0 10Z"), "M0 0H10V10H0Z");
    assert_eq!(
        again("M1.23456 2 L3 4.5 q1 1 2 0"),
        "M1.235 2L3 4.5Q4 5.5 5 4.5"
    );
    assert_eq!(again("M0 0C1 1 2 2 3 0Z M5 5H6"), "M0 0C1 1 2 2 3 0ZM5 5H6");
    // What goes on after an end starts where the last one did.
    assert_eq!(again("M0 0H4V4Z L-1 -1"), "M0 0H4V4ZM0 0L-1 -1");
    let path = Path::from_svg("M0.004 0 L1.006 2").unwrap();
    assert_eq!(data(&path, Fine::Enough), "M0 0L1.01 2");
    assert_eq!(data(&Path::default(), Fine::Very), "");
    // Places without a line say nothing.
    assert_eq!(again("M0 0M1 1L2 2M3 3"), "M1 1L2 2");
}

#[test]
fn round_corners_are_curves_and_sharp_ones_are_none() {
    let rect = Rect::from_wh(20.0, 10.0);
    let path = Path::rrect(RRect::new_rect_xy(rect, 5.0, 5.0), None);
    let data = data(&path, Fine::Very);
    assert_eq!(data.matches('C').count(), 4, "{data}");
    assert!(!data.contains("NaN"));
}

proptest! {
    #![proptest_config(zoba_file::testing::config(128))]

    /// A path that is written and read again covers the same area.
    #[test]
    fn what_is_written_is_the_same_shape(
        points in proptest::collection::vec((0..500, 0..500), 7..20),
        kinds in proptest::collection::vec(0..4_usize, 6),
    ) {
        let mut wanted = String::new();
        let at = |at: usize| {
            let (x, y) = points[at % points.len()];
            format!("{} {}", f64::from(x) / 7.0, f64::from(y) / 7.0)
        };
        let mut next = 0;
        let mut take = || { next += 1; at(next) };
        wanted.extend(["M", &*take()]);
        for kind in &kinds {
            let (how, places) = [("L", 1), ("Q", 2), ("A20 30 0 0 1 ", 1), ("C", 3)][*kind];
            wanted.push_str(how);
            for _ in 0..places {
                wanted.extend([&*take(), " "]);
            }
        }
        wanted.push('Z');
        let path = Path::from_svg(&wanted).unwrap();
        let again = Path::from_svg(data(&path, Fine::Very)).unwrap();
        let covers = |x: i16, y: i16, out: (f32, f32)| {
            path.contains((f32::from(x) + out.0, f32::from(y) + out.1))
        };
        for (x, y) in (0..72).step_by(5).flat_map(|x| (0..72).step_by(5).map(move |y| (x, y))) {
            let is_in = covers(x, y, (0.0, 0.0));
            // Right at an edge, a hair more or less decides.
            let near = [(0.1, 0.0), (-0.1, 0.0), (0.0, 0.1), (0.0, -0.1)];
            if near.into_iter().all(|out| covers(x, y, out) == is_in) {
                prop_assert_eq!(again.contains((f32::from(x), f32::from(y))), is_in, "{} {}: {}", x, y, &wanted);
            }
        }
    }
}
