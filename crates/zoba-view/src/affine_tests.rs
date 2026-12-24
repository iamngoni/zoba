//
//  Zoba
//  affine_tests.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for the ways between spaces.

use proptest::prelude::*;
use zoba_doc::{Shape, testing::path};

use super::*;

fn node(rect: Rect, rotate: f64, flip: Option<Flip>) -> Node {
    Node {
        rect,
        rotate,
        flip,
        ..Node::new(path("card0001"), "Card", Shape::Rect)
    }
}

fn near(a: (f64, f64), b: (f64, f64)) -> bool {
    (a.0 - b.0).abs() < 1e-6 && (a.1 - b.1).abs() < 1e-6
}

#[test]
fn a_node_turns_about_its_middle() {
    let rect = Rect::new(10.0, 20.0, 40.0, 20.0);
    let way = Affine::of(&node(rect, 90.0, None));
    // The top-left corner ends up at the top right.
    assert!(near(way.apply(0.0, 0.0), (40.0, 10.0)));
    assert!(near(way.apply(20.0, 10.0), (30.0, 30.0)));
    assert_eq!(way.around(&Rect::new(0.0, 0.0, 40.0, 20.0)).w.round(), 20.0);
    assert!(!way.is_upright());
    let way = Affine::of(&node(rect, 0.0, Some(Flip::X)));
    assert!(near(way.apply(0.0, 0.0), (50.0, 20.0)));
    assert!(way.is_upright());
    let way = Affine::of(&node(rect, 0.0, Some(Flip::Both)));
    assert!(near(way.apply(0.0, 0.0), (50.0, 40.0)));
    assert_eq!(
        Affine::of(&node(rect, 0.0, Some(Flip::None))),
        Affine::moved(10.0, 20.0)
    );
    let way = Affine::of(&node(rect, 0.0, Some(Flip::Y)));
    assert!(near(way.apply(0.0, 0.0), (10.0, 40.0)));
}

#[test]
fn a_flat_space_has_no_way_back() {
    assert_eq!(Affine::scaled(0.0).back(), None);
    assert_eq!(Affine::default().back(), Some(Affine::HERE));
    assert!((Affine::scaled(3.0).scale() - 3.0).abs() < 1e-9);
}

fn way() -> impl Strategy<Value = Affine> {
    let side = || 1.0..500.0_f64;
    let at = || -900.0..900.0_f64;
    let flip = prop_oneof![
        Just(None),
        Just(Some(Flip::X)),
        Just(Some(Flip::Y)),
        Just(Some(Flip::Both))
    ];
    (at(), at(), side(), side(), -360.0..360.0_f64, flip).prop_map(|(x, y, w, h, rotate, flip)| {
        Affine::of(&node(Rect::new(x, y, w, h), rotate, flip))
    })
}

proptest! {
    #![proptest_config(ProptestConfig {
        rng_seed: proptest::test_runner::RngSeed::Fixed(0x20C1),
        ..ProptestConfig::default()
    })]

    /// Going there and back ends where it began, and going two ways in a row
    /// is the same as going the two joined.
    #[test]
    fn ways_can_be_joined_and_gone_back(
        outer in way(),
        inner in way(),
        x in -500.0..500.0_f64,
        y in -500.0..500.0_f64,
    ) {
        let joined = outer.after(&inner);
        let (mid_x, mid_y) = inner.apply(x, y);
        prop_assert!(near(joined.apply(x, y), outer.apply(mid_x, mid_y)));
        let (there_x, there_y) = joined.apply(x, y);
        let back = joined.back().unwrap().apply(there_x, there_y);
        prop_assert!(near(back, (x, y)), "{:?}", back);
    }

    /// The box around a turned box is the one layout uses.
    #[test]
    fn turned_boxes_agree_with_layout(
        w in 1.0..500.0_f64,
        h in 1.0..500.0_f64,
        rotate in -360.0..360.0_f64,
    ) {
        let node = node(Rect::new(7.0, 9.0, w, h), rotate, None);
        let around = Affine::of(&node).around(&Rect::new(0.0, 0.0, w, h));
        let bounds = node.bounds();
        prop_assert!(near((around.x, around.y), (bounds.x, bounds.y)));
        prop_assert!(near((around.w, around.h), (bounds.w, bounds.h)));
    }
}

#[test]
fn a_layer_can_be_turned_to_look_any_way() {
    for start in [None, Some(Flip::X), Some(Flip::Y), Some(Flip::Both)] {
        for outer in [None, Some(Flip::X), Some(Flip::Y), Some(Flip::Both)] {
            for (one, other) in [(0.0, 0.0), (30.0, 0.0), (-100.0, 45.0), (170.0, 20.0)] {
                let look = |rotate: f64, flip: Option<Flip>| {
                    Affine::of(&node(Rect::new(3.0, 4.0, 20.0, 10.0), rotate, flip))
                };
                let way = look(one, outer).after(&look(other, start));
                let (rotate, flip) = way.turned(start);
                let again = look(rotate, flip);
                // The same way up, if not in the same place.
                for (x, y) in [(1.0, 0.0), (0.0, 1.0)] {
                    let step = |way: &Affine| {
                        let (from, to) = (way.apply(0.0, 0.0), way.apply(x, y));
                        (to.0 - from.0, to.1 - from.1)
                    };
                    let (a, b) = (step(&way), step(&again));
                    assert!(
                        (a.0 - b.0).abs() < 1e-9 && (a.1 - b.1).abs() < 1e-9,
                        "{start:?} in {outer:?}, {one} and {other}: {a:?} {b:?}"
                    );
                }
                let off = (way.angle() - again.angle()).rem_euclid(360.0);
                assert!(off.min(360.0 - off) < 1e-6);
                assert_eq!(way.is_mirrored(), again.is_mirrored());
                if outer.is_none() {
                    assert_eq!(flip, start, "it stays mirrored the way it was");
                }
            }
        }
    }
}
