//
//  Zoba
//  snap_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use proptest::{prelude::*, test_runner::RngSeed};

use super::*;

fn boxes(boxes: &[(f64, f64, f64, f64)]) -> Around {
    Around {
        boxes: boxes
            .iter()
            .map(|(x, y, w, h)| Rect::new(*x, *y, *w, *h))
            .collect(),
        ..Around::default()
    }
}

fn all(moving: (f64, f64, f64, f64), around: &Around) -> Snapped {
    let (x, y, w, h) = moving;
    snap(&Rect::new(x, y, w, h), &Spots::ALL, around, 5.0)
}

#[test]
fn sides_and_middles_catch() {
    let around = boxes(&[(100.0, 0.0, 50.0, 50.0)]);
    let snapped = all((97.0, 200.0, 20.0, 20.0), &around);
    assert_eq!(snapped.by, (3.0, 0.0));
    assert_eq!(snapped.is_caught, (true, false));
    let line = Caught::Line {
        from: (100.0, 0.0),
        to: (100.0, 220.0),
    };
    assert_eq!(snapped.marks, [line]);
    // Its middle on the other's middle.
    assert_eq!(all((113.0, 200.0, 20.0, 20.0), &around).by, (2.0, 0.0));
    // Its right side on the other's left one.
    assert_eq!(all((82.0, 200.0, 20.0, 20.0), &around).by, (-2.0, 0.0));
    assert_eq!(all((60.0, 200.0, 20.0, 20.0), &around), Snapped::default());
}

#[test]
fn the_nearest_thing_wins() {
    let around = boxes(&[(100.0, 0.0, 50.0, 50.0), (102.0, 60.0, 50.0, 50.0)]);
    assert_eq!(all((101.75, 200.0, 7.0, 20.0), &around).by.0, 0.25);
    // The same line through both when they are lined up themselves.
    let around = boxes(&[(100.0, 0.0, 50.0, 50.0), (100.0, 60.0, 30.0, 50.0)]);
    let snapped = all((99.0, 200.0, 7.0, 20.0), &around);
    let line = Caught::Line {
        from: (100.0, 0.0),
        to: (100.0, 220.0),
    };
    assert_eq!(snapped.marks, [line]);
}

#[test]
fn guides_and_the_holder_catch_too() {
    let around = Around {
        holder: Some(Rect::new(0.0, 0.0, 400.0, 800.0)),
        upright: vec![24.0],
        level: vec![60.0],
        ..Around::default()
    };
    assert_eq!(all((22.0, 57.0, 100.0, 30.0), &around).by, (2.0, 3.0));
    // In the middle of the screen, with a line from top to bottom.
    let snapped = all((148.0, 300.0, 100.0, 30.0), &around);
    assert_eq!(snapped.by, (2.0, 0.0));
    let line = Caught::Line {
        from: (200.0, 0.0),
        to: (200.0, 800.0),
    };
    assert_eq!(snapped.marks, [line]);
}

#[test]
fn spaces_come_out_even() {
    // Between two others.
    let around = boxes(&[(0.0, 0.0, 40.0, 40.0), (201.0, 0.0, 40.0, 40.0)]);
    let snapped = all((108.0, 5.0, 21.0, 21.0), &around);
    assert_eq!(snapped.by.0, 2.0);
    assert!(snapped.marks.contains(&Caught::Gap {
        from: (40.0, 15.5),
        to: (110.0, 15.5)
    }));
    assert!(snapped.marks.contains(&Caught::Gap {
        from: (131.0, 15.5),
        to: (201.0, 15.5)
    }));
    // After a row that has a space already, and before it.
    let around = boxes(&[(0.0, 0.0, 40.0, 41.0), (53.0, 0.0, 40.0, 41.0)]);
    let snapped = all((108.0, 7.0, 17.0, 6.0), &around);
    assert_eq!(snapped.by.0, -2.0);
    assert_eq!(
        snapped.marks,
        [
            Caught::Gap {
                from: (40.0, 20.5),
                to: (53.0, 20.5)
            },
            Caught::Gap {
                from: (93.0, 10.0),
                to: (106.0, 10.0)
            },
        ]
    );
    assert_eq!(all((-31.0, 7.0, 17.0, 6.0), &around).by.0, 1.0);
    // What isn't beside it doesn't count.
    assert_eq!(all((108.0, 90.0, 17.0, 11.0), &around).by.0, 0.0);
}

#[test]
fn only_the_side_that_moves_catches() {
    let around = boxes(&[(100.0, 100.0, 50.0, 50.0)]);
    let right = Spots {
        across: &[1.0],
        down: &[],
    };
    let moving = Rect::new(98.0, 98.0, 49.0, 49.0);
    let snapped = snap(&moving, &right, &around, 5.0);
    assert_eq!(snapped.by, (3.0, 0.0));
    assert_eq!(snapped.is_caught, (true, false));
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 400,
        rng_seed: RngSeed::Fixed(24),
        ..ProptestConfig::default()
    })]

    /// It never moves anything further than allowed, and where it says that
    /// something caught there is something.
    #[test]
    fn it_lines_up_or_leaves_alone(
        moving in (0..300_i32, 0..300_i32, 1..90_i32, 1..90_i32),
        others in prop::collection::vec((0..300_i32, 0..300_i32, 1..90_i32, 1..90_i32), 0..6),
    ) {
        let rect = |(x, y, w, h): (i32, i32, i32, i32)| {
            Rect::new(f64::from(x) + 0.4, f64::from(y) + 0.3, f64::from(w), f64::from(h))
        };
        let around = Around {
            boxes: others.iter().map(|own| rect(*own)).collect(),
            ..Around::default()
        };
        let moving = rect(moving);
        let snapped = snap(&moving, &Spots::ALL, &around, 5.0);
        prop_assert!(snapped.by.0.abs() <= 5.0 && snapped.by.1.abs() <= 5.0);
        let after = moving.moved(snapped.by.0, snapped.by.1);
        prop_assert_eq!(snapped.is_caught == (false, false), snapped.marks.is_empty());
        for mark in &snapped.marks {
            match mark {
                Caught::Line { from, to } if (from.0 - to.0).abs() < 1e-9 => {
                    let own = [after.x, after.x + after.w / 2.0, after.right()];
                    prop_assert!(own.iter().any(|x| (x - from.0).abs() < 0.02));
                    prop_assert!(from.1 <= after.y && to.1 >= after.bottom());
                }
                Caught::Line { from, .. } => {
                    let own = [after.y, after.y + after.h / 2.0, after.bottom()];
                    prop_assert!(own.iter().any(|y| (y - from.1).abs() < 0.02));
                }
                Caught::Gap { from, to } => {
                    prop_assert!(to.0 - from.0 > 0.0 || to.1 - from.1 > 0.0);
                }
            }
        }
        // Once it is there, it stays there.
        let again = snap(&after, &Spots::ALL, &around, 5.0);
        prop_assert!(again.by.0.abs() < 0.02 && again.by.1.abs() < 0.02, "{again:?}");
    }
}
