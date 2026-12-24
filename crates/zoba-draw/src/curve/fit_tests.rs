//
//  Zoba
//  fit_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for finding the line a hand meant to draw.

use proptest::{prelude::*, test_runner::RngSeed};

use super::super::{Bond, Curve};
use super::*;

/// How far each place is from a line, at most.
fn off(strand: &Strand, places: &[Place]) -> f64 {
    let curve = Curve {
        strands: vec![strand.clone()],
    };
    let far = places
        .iter()
        .map(|place| curve.nearest(*place, f64::INFINITY).unwrap().away);
    far.fold(0.0, f64::max)
}

fn round(count: u32, share: f64) -> Vec<Place> {
    let places = (0..=count).map(|at| {
        let angle = f64::from(at) / f64::from(count) * std::f64::consts::TAU * share;
        (100.0 + 80.0 * angle.cos(), 100.0 + 80.0 * angle.sin())
    });
    places.collect()
}

#[test]
fn a_round_stroke_becomes_a_few_smooth_pieces() {
    let places = round(200, 0.75);
    let strand = Strand::past(&places, 1.0);
    assert!(strand.knots.len() <= 5, "{}", strand.knots.len());
    assert!(off(&strand, &places) <= 1.05);
    let inner = &strand.knots[1..strand.knots.len() - 1];
    assert!(inner.iter().all(|knot| knot.bond() != Bond::Loose));
}

#[test]
fn a_straight_stroke_has_two_points() {
    let places: Vec<Place> = (0..50).map(|at| (f64::from(at) * 3.0, 20.0)).collect();
    let strand = Strand::past(&places, 1.0);
    assert_eq!(strand.knots.len(), 2);
    assert_eq!(
        (strand.knots[0].at, strand.knots[1].at),
        (places[0], places[49])
    );
}

#[test]
fn a_corner_stays_a_corner() {
    let mut places: Vec<Place> = (0..40).map(|at| (f64::from(at) * 3.0, 0.0)).collect();
    places.extend((0..40).map(|at| (117.0, f64::from(at) * 3.0)));
    let strand = Strand::past(&places, 1.0);
    assert_eq!(strand.knots.len(), 3, "{strand:?}");
    let corner = strand.knots[1];
    assert!(apart(corner.at, (117.0, 0.0)) < 4.0);
    assert_eq!(corner.bond(), Bond::Loose);
}

#[test]
fn a_few_places_are_enough() {
    assert_eq!(Strand::past(&[], 1.0), Strand::default());
    let one = Strand::past(&[(5.0, 5.0), (5.0, 5.0)], 1.0);
    assert_eq!(one.knots, [Knot::new((5.0, 5.0))]);
    let short = Strand::past(&[(5.0, 5.0), (5.0, 5.0), (5.1, 5.0)], 1.0);
    assert_eq!(short.knots[1].at, (5.1, 5.0), "where it ended");
    let two = Strand::past(&[(0.0, 0.0), (30.0, 0.0)], 1.0);
    assert_eq!(two.knots.len(), 2);
    let three = Strand::past(&[(0.0, 0.0), (30.0, 5.0), (60.0, 0.0)], 1.0);
    assert!(off(&three, &[(30.0, 5.0)]) <= 1.0);
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 120,
        rng_seed: RngSeed::Fixed(24),
        ..ProptestConfig::default()
    })]

    /// Whatever a pencil does, the line starts and ends where it did and goes
    /// past every place.
    #[test]
    fn a_line_goes_past_every_place(
        steps in prop::collection::vec((-12.0_f64..12.0, -12.0_f64..12.0), 1..120),
        most in 0.5_f64..4.0,
    ) {
        let mut at = (0.0, 0.0);
        let mut places = vec![at];
        for (x, y) in steps {
            at = (at.0 + x, at.1 + y);
            places.push(at);
        }
        let strand = Strand::past(&places, most);
        prop_assert!(strand.knots.len() <= places.len());
        prop_assert_eq!(strand.knots.last().unwrap().at, *places.last().unwrap());
        if strand.knots.len() > 1 {
            prop_assert_eq!(strand.knots[0].at, places[0]);
            // Places that are nearly on top of each other are left out first.
            prop_assert!(off(&strand, &places) <= most * 1.5 + 0.01);
        }
        for knot in &strand.knots {
            let all = [Some(knot.at), knot.before, knot.after];
            prop_assert!(all.into_iter().flatten().all(|(x, y)| x.is_finite() && y.is_finite()));
        }
    }
}
