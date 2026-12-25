//
//  Zoba
//  size_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for the sizes that layers get at first.

use super::*;
use crate::piece::{Flow, Hint, Piece, What};

/// A box that is seen, and one with others in it.
fn seen([x, y, w, h]: [f64; 4]) -> Piece {
    let mut own = Piece {
        rect: Rect::new(x, y, w, h),
        what: What::Layer,
        ..Piece::default()
    };
    (own.hint.w, own.hint.h) = (Side::Is, Side::Is);
    own.set("fill", "#C8562F");
    own
}

fn holds([x, y, w, h]: [f64; 4], kids: Vec<Piece>) -> Piece {
    Piece {
        rect: Rect::new(x, y, w, h),
        what: What::Holds(kids),
        ..Piece::default()
    }
}

/// A page with a box in it, this much higher than what is in that.
fn page(more: f64) -> Layer {
    let words = holds(
        [0.0, 40.0, 400.0, 140.0 + more],
        vec![
            seen([0.0, 40.0, 200.0, 60.0]),
            seen([0.0, 120.0, 400.0, 60.0]),
        ],
    );
    let all = vec![seen([0.0, 0.0, 400.0, 20.0]), words];
    let mut own = arrange::arrange(holds([0.0, 0.0, 400.0, 180.0 + more], all));
    size(&mut own);
    own
}

#[test]
fn a_box_has_the_space_below_what_is_in_it_inside() {
    let own = page(24.0);
    let inner = &own.kids[1];
    assert_eq!((own.h, inner.h), (Size::Hug, Size::Hug));
    assert_eq!(inner.plan.as_ref().unwrap().padding, [0.0, 0.0, 24.0, 0.0]);
    // A little less is only how letters stand, and a lot is no space.
    for more in [1.5, 100.0] {
        let own = page(more);
        let padding = own.kids[1].plan.as_ref().unwrap().padding;
        assert!(
            padding[2] < 24.0 || padding[2] > 64.0,
            "{more}: {padding:?}"
        );
    }
}

#[test]
fn limits_go_with_what_they_limit() {
    let mut own = Layer::default();
    (own.most, own.least) = (Some(300.0), Some(200.0));
    Axis::Across.give(&mut own, Size::Fill);
    Axis::Down.give(&mut own, Size::Hug);
    assert_eq!((own.most, own.least), (Some(300.0), Some(200.0)));
    Axis::Across.give(&mut own, Size::Is);
    Axis::Down.give(&mut own, Size::Fill);
    assert_eq!((own.most, own.least), (None, None));
}

#[test]
fn a_height_that_was_told_stays_beside_what_grows() {
    // It holds things that are anywhere, and so it can't be as high as they
    // are.
    let mut loose = holds(
        [0.0, 0.0, 100.0, 50.0],
        vec![seen([0.0, 0.0, 60.0, 30.0]), seen([40.0, 20.0, 60.0, 30.0])],
    );
    (loose.hint.w, loose.hint.h) = (Side::Is, Side::Is);
    let mut all = holds(
        [0.0, 0.0, 100.0, 300.0],
        vec![loose, seen([0.0, 60.0, 100.0, 20.0])],
    );
    all.hint = Hint {
        flow: Flow::Column {
            justify: Justify::Start,
        },
        w: Side::Is,
        h: Side::Is,
        ..Hint::default()
    };
    let mut own = arrange::arrange(all);
    size(&mut own);
    assert_eq!(own.kids[0].h, Size::Is, "{own:#?}");
}
