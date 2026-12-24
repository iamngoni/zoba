//
//  Zoba
//  curves_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use std::f64::consts::TAU;

use super::*;

/// Points along a shape, given as a function of how far round one is.
fn around(count: usize, place: impl Fn(f64) -> (f64, f64)) -> Vec<Point> {
    #[expect(clippy::cast_precision_loss, reason = "a small number")]
    let at = |step: usize| place(step as f64 / count as f64);
    (0..count)
        .map(|step| {
            let (x, y) = at(step);
            Point::new(x, y)
        })
        .collect()
}

#[test]
fn an_egg_is_four_curves() {
    let egg = around(300, |part| {
        let angle = part * TAU;
        (50.0 + 40.0 * angle.cos(), 50.0 + 24.0 * angle.sin())
    });
    let outline = closed(&egg, 0.45).unwrap();
    assert_eq!(outline.pieces.len(), 4, "{outline:?}");
    assert!(
        outline.start.away(Point::new(50.0, 26.0)) < 0.4,
        "{outline:?}"
    );
}

#[test]
fn a_few_points_make_no_outline() {
    let points = around(3, |part| (part, part));
    assert_eq!(closed(&points, 0.45), None);
    let square = around(4, |part| {
        let angle = part * TAU;
        (3.0 * angle.cos(), 3.0 * angle.sin())
    });
    assert!(closed(&square, 0.45).is_some());
}

#[test]
fn a_line_between_two_arcs_is_a_line() {
    // Level for 40, then down along a quarter of a circle.
    let mut way: Vec<Point> = (0..60)
        .map(|step| Point::new(f64::from(step) * 40.0 / 60.0, 10.0))
        .collect();
    way.extend((0..=60).map(|step| {
        let angle = f64::from(step) / 60.0 * TAU / 4.0;
        Point::new(40.0 + 30.0 * angle.sin(), 40.0 - 30.0 * angle.cos())
    }));
    let outline = open(&way, (false, false), 0.45);
    let [Piece::Line(turn), Piece::Curve(_, _, end)] = outline.pieces.as_slice() else {
        panic!("{outline:?}");
    };
    assert!(
        (turn.y - outline.start.y).abs() < 1e-9,
        "level is exactly level"
    );
    assert!((turn.y - 10.0).abs() < 0.03, "{turn:?}");
    assert!((36.0..45.0).contains(&turn.x), "{turn:?}");
    assert_eq!(*end, Point::new(70.0, 40.0));
}

#[test]
fn a_wide_curve_has_no_straight_parts() {
    for radius in [120.0, 400.0, 1000.0] {
        let arc: Vec<Point> = (0..400)
            .map(|step| {
                let angle = f64::from(step) * 0.75 / radius;
                // As noisy as edges in pictures are.
                let noise = f64::from(step * 7919 % 13 - 6) * 0.012;
                let far = radius + noise;
                Point::new(far * angle.sin(), far * (1.0 - angle.cos()))
            })
            .collect();
        assert_eq!(runs(&arc), [], "with a radius of {radius}");
    }
}

#[test]
fn a_spike_comes_back() {
    let mut way: Vec<Point> = (0..40)
        .map(|step| Point::new(f64::from(step), 0.0))
        .collect();
    way.extend((0..40).map(|step| Point::new(39.0 - f64::from(step), 0.02 * f64::from(step))));
    let outline = open(&way, (false, false), 0.45);
    let ends: Vec<Point> = outline.pieces.iter().map(Piece::end).collect();
    assert!(ends.iter().any(|end| end.x > 38.0), "{ends:?}");
}
