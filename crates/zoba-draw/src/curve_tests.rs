//
//  Zoba
//  curve_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for lines as the points they go through.

#![allow(clippy::float_cmp, reason = "the numbers are known")]

use proptest::{prelude::*, sample::Index, test_runner::RngSeed};
use skia_safe::{PathDirection, RRect, Rect as SkRect};

use super::*;

fn read(data: &str) -> Curve {
    Curve::read(data).unwrap()
}

fn is_near(a: Place, b: Place, most: f64) -> bool {
    apart(a, b) <= most
}

#[test]
fn a_path_is_the_points_it_goes_through() {
    let curve = read("M0 0L10 0C10 5 5 10 0 10Z");
    let [strand] = &curve.strands[..] else {
        panic!("{curve:?}");
    };
    assert!(strand.is_closed);
    assert_eq!(strand.pieces(), 3);
    assert_eq!(
        strand.knots,
        [
            Knot::new((0.0, 0.0)),
            Knot {
                at: (10.0, 0.0),
                before: None,
                after: Some((10.0, 5.0))
            },
            Knot {
                at: (0.0, 10.0),
                before: Some((5.0, 10.0)),
                after: None
            },
        ]
    );
    assert_eq!(curve.svg(), "M0 0L10 0C10 5 5 10 0 10Z");
    assert!(Curve::read("nonsense").is_none());
}

#[test]
fn a_path_that_comes_back_ends_in_its_first_point() {
    // The last point and the first are the same place.
    let curve = read("M0 0L10 0C10 5 5 10 0 0Z");
    assert_eq!(curve.strands[0].knots.len(), 2);
    assert_eq!(curve.strands[0].knots[0].before, Some((5.0, 10.0)));
    assert_eq!(curve.svg(), "M0 0L10 0C10 5 5 10 0 0Z");
    // Without closing it, it has two ends that happen to meet.
    let curve = read("M0 0L10 0L10 10L0 0");
    assert_eq!(curve.strands[0].knots.len(), 4);
    assert!(!curve.strands[0].is_closed);
}

#[test]
fn several_lines_are_one_shape() {
    let curve = read("M0 0L10 0ZM5 5L8 8M1 1M20 20L30 30L20 40Z");
    let count: Vec<_> = curve
        .strands
        .iter()
        .map(|own| (own.knots.len(), own.is_closed))
        .collect();
    assert_eq!(count, [(2, true), (2, false), (3, true)]);
    assert_eq!(curve.spots().count(), 7);
    assert_eq!(curve.svg(), "M0 0L10 0ZM5 5L8 8M20 20L30 30L20 40Z");
    // Drawing goes on from where a line was closed.
    let curve = read("M0 0L10 0L10 10ZL5 9");
    assert_eq!(curve.strands[1].knots[0].at, (0.0, 0.0));
    assert_eq!(curve.bounds(), Some(Rect::new(0.0, 0.0, 10.0, 10.0)));
    assert_eq!(Curve::default().bounds(), None);
}

#[test]
fn round_shapes_have_a_point_on_each_side() {
    let circle = Path::oval(SkRect::from_wh(100.0, 100.0), None::<PathDirection>);
    let curve = Curve::from(&circle);
    assert_eq!(curve.strands[0].knots.len(), 4);
    for (_, knot) in curve.spots() {
        assert_eq!(knot.bond(), Bond::Even);
    }
    for at in 0..4 {
        let piece = curve.strands[0].piece(at).unwrap();
        for step in 0..=20 {
            let (x, y) = piece.at(f64::from(step) / 20.0);
            let radius = (x - 50.0).hypot(y - 50.0);
            assert!((radius - 50.0).abs() < 0.02, "{radius}");
        }
    }
    let rounded = RRect::new_rect_xy(SkRect::from_wh(100.0, 60.0), 10.0, 10.0);
    let curve = Curve::from(&Path::rrect(rounded, None::<PathDirection>));
    assert_eq!(curve.strands[0].knots.len(), 8);
    // A curve with one handle is one with two that share a place.
    let quad = read("M0 0Q5 10 10 0");
    let middle = quad.strands[0].piece(0).unwrap().at(0.5);
    assert!(is_near(middle, (5.0, 5.0), 1e-6), "{middle:?}");
}

#[test]
fn handles_go_together() {
    let knot = Knot::pulled((10.0, 10.0), (15.0, 10.0));
    assert_eq!(knot.before, Some((5.0, 10.0)));
    assert_eq!(knot.bond(), Bond::Even);
    assert_eq!(Knot::new((1.0, 1.0)).bond(), Bond::Loose);
    let on_it = Knot::pulled((1.0, 1.0), (1.0, 1.0));
    assert_eq!(on_it.bond(), Bond::Loose);

    let mut even = knot;
    even.pull(true, (10.0, 20.0), Bond::Even);
    assert_eq!(even.before, Some((10.0, 0.0)));
    let mut smooth = Knot {
        before: Some((8.0, 10.0)),
        ..knot
    };
    assert_eq!(smooth.bond(), Bond::Smooth);
    smooth.pull(true, (10.0, 20.0), Bond::Smooth);
    assert_eq!(smooth.before, Some((10.0, 8.0)), "as long as it was");
    smooth.pull(false, (0.0, 10.0), Bond::Smooth);
    assert_eq!(smooth.after, Some((20.0, 10.0)));
    let mut loose = knot;
    loose.pull(false, (3.0, 3.0), Bond::Loose);
    assert_eq!(loose.after, Some((15.0, 10.0)));
    assert_eq!(loose.bond(), Bond::Loose);
}

#[test]
fn a_point_is_made_smooth_along_its_neighbours() {
    let mut strand = read("M0 0L30 30L60 0").strands.remove(0);
    strand.smooth(1);
    let knot = strand.knots[1];
    let (before, after) = (knot.before.unwrap(), knot.after.unwrap());
    assert_eq!((before.1, after.1), (30.0, 30.0), "level, as they are");
    assert_eq!(knot.bond(), Bond::Even);
    // An end bends towards the only one next to it.
    strand.smooth(0);
    assert!(strand.knots[0].after.is_some() && strand.knots[0].before.is_none());
    strand.smooth(2);
    assert!(strand.knots[2].before.is_some() && strand.knots[2].after.is_none());
    strand.smooth(9);
    // In a closed line there are no ends.
    let mut strand = read("M0 0L30 30L60 0Z").strands.remove(0);
    strand.smooth(0);
    assert_eq!(strand.knots[0].bond(), Bond::Smooth);
    // Where both neighbours are in one place there is no direction.
    let mut strand = read("M0 0L30 30L0 0").strands.remove(0);
    strand.smooth(1);
    assert_eq!(strand.knots[1], Knot::new((30.0, 30.0)));
}

#[test]
fn points_are_taken_out() {
    let mut curve = read("M0 0L10 0L10 10L0 10ZM20 20L30 30");
    curve.remove(&[Spot::new(0, 1)]);
    assert_eq!(curve.svg(), "M0 0L10 10L0 10ZM20 20L30 30");
    // Two corners are a line, and one point is nothing.
    curve.remove(&[Spot::new(0, 0), Spot::new(1, 0)]);
    assert_eq!(curve.svg(), "M10 10L0 10");
    // A round one can have only two.
    let mut round = read("M0 0C0 10 10 10 10 0C10 -10 5 -10 5 -5C5 0 0 -5 0 0Z");
    round.remove(&[Spot::new(0, 2)]);
    assert!(round.strands[0].is_closed);
}

#[test]
fn lines_are_joined_at_their_ends() {
    let two = read("M0 0L10 0M20 0L30 0");
    let svg = |from: (usize, usize), to: (usize, usize)| {
        let mut curve = two.clone();
        let (from, to) = (Spot::new(from.0, from.1), Spot::new(to.0, to.1));
        let at = curve.join(from, to)?;
        Some((curve.svg(), at))
    };
    let joined = |svg: &str, knot| Some((svg.to_owned(), Spot::new(0, knot)));
    assert_eq!(svg((0, 1), (1, 0)), joined("M0 0L10 0L20 0L30 0", 2));
    assert_eq!(svg((0, 1), (1, 1)), joined("M0 0L10 0L30 0L20 0", 2));
    assert_eq!(svg((0, 0), (1, 0)), joined("M10 0L0 0L20 0L30 0", 2));
    assert_eq!(svg((1, 0), (0, 1)), joined("M30 0L20 0L10 0L0 0", 2));
    assert_eq!(svg((0, 0), (0, 1)), joined("M0 0L10 0ZM20 0L30 0", 1));
    assert_eq!(svg((0, 0), (0, 0)), None);
    let mut closed = read("M0 0L10 0L10 10ZM20 0L30 0");
    assert_eq!(closed.join(Spot::new(1, 0), Spot::new(0, 1)), None);
}

#[test]
fn what_is_not_there_changes_nothing() {
    let mut strand = read("M0 0L10 0").strands.remove(0);
    let was = strand.clone();
    assert_eq!(strand.piece(1), None);
    assert_eq!(strand.cut(1, 0.5), None);
    strand.bend(1, Some([(0.0, 0.0), (1.0, 1.0)]));
    assert_eq!(strand, was);
    assert_eq!(Strand::default().pieces(), 0);
    let mut curve = Curve::default();
    assert!(curve.knot(Spot::new(0, 0)).is_none());
    assert!(curve.knot_mut(Spot::new(3, 0)).is_none());
    assert!(!curve.is_end(Spot::new(0, 0)));
    assert_eq!(curve.svg(), "");
    let empty = Curve {
        strands: vec![Strand::default()],
    };
    assert_eq!(empty.svg(), "");
    assert!(empty.path().is_empty());
}

#[test]
fn a_flat_curve_turns_nowhere() {
    let flat = Piece {
        from: (0.0, 5.0),
        handles: Some([(3.0, 5.0), (6.0, 5.0)]),
        to: (9.0, 5.0),
    };
    assert_eq!(flat.bounds(), Rect::new(0.0, 5.0, 9.0, 0.0));
    // The turn of this one is where the formula has nothing to divide by.
    let even = Piece {
        from: (0.0, 0.0),
        handles: Some([(1.0, 2.0), (2.0, 2.0)]),
        to: (3.0, 0.0),
    };
    assert_eq!(even.bounds(), Rect::new(0.0, 0.0, 3.0, 1.5));
}

fn place() -> impl Strategy<Value = Place> {
    (-500_i32..500, -500_i32..500).prop_map(|(x, y)| (f64::from(x) / 4.0, f64::from(y) / 4.0))
}

fn knot() -> impl Strategy<Value = Knot> {
    let handle = || prop::option::weighted(0.6, place());
    (place(), handle(), handle()).prop_map(|(at, before, after)| {
        let own = |handle: Option<Place>| handle.filter(|own| !is_same(*own, at));
        Knot {
            at,
            before: own(before),
            after: own(after),
        }
    })
}

/// Lines no two points of which follow each other in the same place.
fn curve() -> impl Strategy<Value = Curve> {
    let strand = (prop::collection::vec(knot(), 2..7), any::<bool>());
    let strand = strand.prop_map(|(mut knots, is_closed)| {
        knots.dedup_by(|a, b| is_same(a.at, b.at));
        let ends =
            |knots: &[Knot]| knots.len() > 1 && is_same(knots[0].at, knots[knots.len() - 1].at);
        while ends(&knots) {
            knots.pop();
        }
        if !is_closed && let [first, .., last] = &mut knots[..] {
            // What is before the start or after the end bends nothing.
            first.before = None;
            last.after = None;
        }
        Strand { knots, is_closed }
    });
    prop::collection::vec(strand, 1..4).prop_map(|mut strands| {
        strands.retain(|strand| strand.knots.len() > 1);
        Curve { strands }
    })
}

/// The same places along a curve, whichever points it is written with.
fn walk(strand: &Strand) -> Vec<Place> {
    let pieces = (0..strand.pieces()).filter_map(|at| strand.piece(at));
    let steps = pieces.flat_map(|piece| (0..=8).map(move |at| piece.at(f64::from(at) / 8.0)));
    steps.collect()
}

fn same_place(a: Option<Place>, b: Option<Place>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => is_near(a, b, 0.002),
        (None, None) => true,
        _ => false,
    }
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 300,
        rng_seed: RngSeed::Fixed(24),
        ..ProptestConfig::default()
    })]

    #[test]
    fn writing_and_reading_gives_the_same_line(curve in curve()) {
        for again in [read(&format!("{}M0 0", curve.svg())), Curve::from(&curve.path())] {
            prop_assert_eq!(again.strands.len(), curve.strands.len());
            for (new, old) in again.strands.iter().zip(&curve.strands) {
                prop_assert_eq!(new.is_closed, old.is_closed);
                prop_assert_eq!(new.knots.len(), old.knots.len());
                for at in 0..old.pieces() {
                    let (new, old) = (new.piece(at).unwrap(), old.piece(at).unwrap());
                    prop_assert!(is_near(new.from, old.from, 0.002));
                    prop_assert!(is_near(new.to, old.to, 0.002));
                    // Two handles on their points are none.
                    for (a, b) in new.bends().into_iter().zip(old.bends()) {
                        let is_same = same_place(Some(a), Some(b));
                        prop_assert!(is_same || old.handles.is_none() || new.handles.is_none());
                    }
                }
            }
        }
    }

    #[test]
    fn a_new_point_leaves_the_line_as_it_is(
        curve in curve(),
        at in any::<Index>(),
        along in 0.05_f64..0.95,
    ) {
        for strand in &curve.strands {
            let knot = at.index(strand.pieces());
            let piece = strand.piece(knot).unwrap();
            let mut cut = strand.clone();
            let new = cut.cut(knot, along).unwrap();
            prop_assert!(is_near(cut.knots[new].at, piece.at(along), 1e-6));
            prop_assert_eq!(cut.pieces(), strand.pieces() + 1);
            for step in 0..=10 {
                let share = f64::from(step) / 10.0;
                let (one, other) = (cut.piece(new - 1).unwrap(), cut.piece(new).unwrap());
                prop_assert!(is_near(one.at(share), piece.at(share * along), 1e-6));
                let rest = along + share * (1.0 - along);
                prop_assert!(is_near(other.at(share), piece.at(rest), 1e-6));
            }
        }
    }

    #[test]
    fn a_box_holds_the_line_and_no_more(curve in curve()) {
        for strand in &curve.strands {
            let alone = Curve { strands: vec![strand.clone()] };
            let bounds = alone.bounds().unwrap();
            let all = walk(strand);
            for (x, y) in &all {
                prop_assert!(bounds.grown(1e-6).holds(*x, *y));
            }
            // Skia finds the same one.
            let own = alone.path().compute_tight_bounds();
            for (a, b) in [
                (bounds.x, own.left), (bounds.y, own.top),
                (bounds.right(), own.right), (bounds.bottom(), own.bottom),
            ] {
                prop_assert!((a - f64::from(b)).abs() < 0.01, "{bounds:?} {own:?}");
            }
        }
    }

    #[test]
    fn nothing_on_a_line_is_closer_than_the_nearest(curve in curve(), to in place()) {
        let near = curve.nearest(to, f64::INFINITY).unwrap();
        prop_assert!((apart(near.at, to) - near.away).abs() < 1e-9);
        let piece = curve.strands[near.spot.strand].piece(near.spot.knot).unwrap();
        prop_assert!(is_near(piece.at(near.along), near.at, 1e-9));
        let closest = curve.strands.iter().flat_map(walk).map(|own| apart(own, to));
        prop_assert!(near.away <= closest.fold(f64::INFINITY, f64::min) + 1e-6);
        prop_assert_eq!(curve.nearest(to, near.away * 0.99 - 1e-6), None);
    }

    #[test]
    fn a_bent_line_goes_where_it_is_pulled(
        curve in curve(),
        along in 0.0_f64..=1.0,
        to in place(),
    ) {
        let piece = curve.strands[0].piece(0).unwrap();
        let bent = piece.bent(along, to);
        prop_assert_eq!((bent.from, bent.to), (piece.from, piece.to));
        let along = along.clamp(0.05, 0.95);
        prop_assert!(is_near(bent.at(along), to, 1e-6));
    }

    #[test]
    fn going_the_other_way_is_the_same_line(curve in curve()) {
        for strand in &curve.strands {
            let mut other = strand.clone();
            other.turn_round();
            prop_assert_eq!(other.bounds_of(), strand.bounds_of());
            other.turn_round();
            prop_assert_eq!(&other, strand);
        }
    }

    #[test]
    fn moving_every_point_moves_the_line(curve in curve(), by in place()) {
        let to = |(x, y): Place| (x + by.0, y + by.1);
        let moved = curve.map(to);
        for (new, old) in moved.strands.iter().zip(&curve.strands) {
            for (new, old) in walk(new).into_iter().zip(walk(old)) {
                prop_assert!(is_near(new, to(old), 1e-6));
            }
        }
    }
}

impl Strand {
    fn bounds_of(&self) -> [i64; 4] {
        let alone = Curve {
            strands: vec![self.clone()],
        };
        let own = alone.bounds().unwrap();
        #[expect(clippy::cast_possible_truncation, reason = "small numbers")]
        [own.x, own.y, own.w, own.h].map(|side| (side * 1000.0).round() as i64)
    }
}
