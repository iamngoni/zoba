//
//  Zoba
//  crop_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for which part of a picture shows.

use proptest::{prelude::*, test_runner::RngSeed};

use super::*;

const ALL: [f64; 4] = [0.0, 0.0, 1.0, 1.0];
const PHOTO: (f64, f64) = (400.0, 200.0);

fn cut(fit: Fit, crop: [f64; 4]) -> Cut {
    Cut::new(fit, crop, PHOTO, (100.0, 100.0)).unwrap()
}

fn numbers(rect: &Rect) -> [f64; 4] {
    [rect.x, rect.y, rect.w, rect.h].map(|own| (own * 1000.0).round() / 1000.0)
}

fn shares(cut: &Cut) -> [f64; 4] {
    cut.crop().map(Real::get)
}

#[test]
fn a_picture_lies_the_way_it_is_drawn() {
    assert_eq!(
        numbers(&cut(Fit::Cover, ALL).whole),
        [-50.0, 0.0, 200.0, 100.0]
    );
    assert_eq!(
        numbers(&cut(Fit::Stretch, ALL).whole),
        [0.0, 0.0, 100.0, 100.0]
    );
    let half = [0.5, 0.0, 1.0, 1.0];
    assert_eq!(
        numbers(&cut(Fit::Cover, half).whole),
        [-100.0, 0.0, 200.0, 100.0]
    );
    // What doesn't reach every side is made larger, so that it does.
    assert_eq!(
        numbers(&cut(Fit::Contain, ALL).whole),
        [-50.0, 0.0, 200.0, 100.0]
    );
    assert_eq!(
        numbers(&cut(Fit::Tile, ALL).whole),
        [0.0, 0.0, 400.0, 200.0]
    );
    let small = Cut::new(Fit::Tile, ALL, (50.0, 10.0), (100.0, 100.0)).unwrap();
    assert_eq!(
        numbers(&small.whole).map(|own| own as i32),
        [-200, 0, 500, 100]
    );
    assert!(Cut::new(Fit::Cover, [0.5, 0.0, 0.5, 1.0], PHOTO, (9.0, 9.0)).is_none());
    assert!(Cut::new(Fit::Cover, ALL, PHOTO, (0.0, 9.0)).is_none());
}

#[test]
fn a_picture_moves_as_far_as_it_reaches() {
    let own = cut(Fit::Cover, ALL);
    assert_eq!(shares(&own), [0.25, 0.0, 0.75, 1.0]);
    let now = own.moved((30.0, 40.0));
    assert_eq!(numbers(&now.whole), [-20.0, 0.0, 200.0, 100.0]);
    assert_eq!(shares(&now), [0.1, 0.0, 0.6, 1.0]);
    assert_eq!(numbers(&own.moved((900.0, 0.0)).whole)[0], 0.0);
    assert_eq!(numbers(&own.moved((-900.0, 0.0)).whole)[0], -100.0);
}

#[test]
fn the_frame_moves_over_the_picture() {
    let own = cut(Fit::Cover, ALL);
    let now = own.framed(Grip::new(1, 1), (130.0, 60.0), false, false);
    assert_eq!(numbers(&now.frame), [0.0, 0.0, 130.0, 60.0]);
    assert_eq!(now.whole, own.whole);
    let now = own.framed(Grip::new(-1, 0), (-90.0, 60.0), false, false);
    assert_eq!(
        numbers(&now.frame),
        [-50.0, 0.0, 150.0, 100.0],
        "as far as it goes"
    );
    let now = own.framed(Grip::new(1, 1), (20.0, 40.0), true, false);
    assert_eq!(numbers(&now.frame), [0.0, 0.0, 40.0, 40.0]);
    let now = own.framed(Grip::new(1, 0), (80.0, 40.0), false, true);
    assert_eq!(numbers(&now.frame), [20.0, 0.0, 60.0, 100.0]);
    let now = own.framed(Grip::new(0, 1), (0.0, 50.0), true, false);
    assert_eq!(
        numbers(&now.frame),
        [25.0, 0.0, 50.0, 50.0],
        "about its middle"
    );
    let now = own.framed(Grip::new(-1, -1), (400.0, 400.0), false, false);
    assert_eq!(numbers(&now.frame), [99.0, 99.0, 1.0, 1.0]);
}

#[test]
fn a_picture_gets_larger_from_a_corner() {
    let own = cut(Fit::Cover, ALL);
    let now = own.sized(Grip::new(1, 1), (250.0, 100.0));
    assert_eq!(numbers(&now.whole), [-50.0, 0.0, 300.0, 150.0]);
    // Not smaller than what it has to reach.
    let now = own.sized(Grip::new(-1, 0), (90.0, 0.0));
    assert!(now.whole.x <= 0.0);
    assert_eq!(now.fit(PHOTO), Fit::Cover);
    assert_eq!(cut(Fit::Stretch, ALL).fit(PHOTO), Fit::Stretch);
}

#[derive(Clone, Copy, Debug)]
enum Step {
    Move((f64, f64)),
    Frame(Grip, (f64, f64), bool, bool),
    Size(Grip, (f64, f64)),
}

fn step() -> impl Strategy<Value = Step> {
    let place = || (-400.0..500.0_f64, -400.0..500.0_f64);
    let grips: Vec<Grip> = Grip::CORNERS.into_iter().chain(Grip::SIDES).collect();
    let grip = prop::sample::select(grips);
    let corner = prop::sample::select(Grip::CORNERS.to_vec());
    prop_oneof![
        place().prop_map(Step::Move),
        (grip, place(), any::<bool>(), any::<bool>())
            .prop_map(|(grip, to, even, middle)| Step::Frame(grip, to, even, middle)),
        (corner, place()).prop_map(|(grip, to)| Step::Size(grip, to)),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig {
        rng_seed: RngSeed::Fixed(24),
        cases: 400,
        ..ProptestConfig::default()
    })]

    #[test]
    fn a_picture_always_reaches_every_side(
        fit in prop::sample::select(vec![Fit::Cover, Fit::Contain, Fit::Stretch, Fit::Tile]),
        photo in (10.0..900.0_f64, 10.0..900.0_f64),
        size in (5.0..500.0_f64, 5.0..500.0_f64),
        steps in prop::collection::vec(step(), 0..6),
    ) {
        let mut own = Cut::new(fit, ALL, photo, size).unwrap();
        for step in steps {
            let before = own;
            own = match step {
                Step::Move(by) => own.moved(by),
                Step::Frame(grip, to, even, middle) => own.framed(grip, to, even, middle),
                Step::Size(grip, to) => own.sized(grip, to),
            };
            if matches!(step, Step::Frame(..)) {
                prop_assert_eq!(before.whole, own.whole);
            } else {
                prop_assert_eq!(before.frame, own.frame);
            }
            let (frame, whole) = (&own.frame, &own.whole);
            let slack = 1e-6 * (1.0 + whole.w + whole.h);
            prop_assert!(whole.x <= frame.x + slack && whole.y <= frame.y + slack, "{own:?} {step:?}");
            prop_assert!(whole.right() >= frame.right() - slack, "{own:?} {step:?}");
            prop_assert!(whole.bottom() >= frame.bottom() - slack, "{own:?} {step:?}");
            prop_assert!(frame.w >= LEAST - 1e-9 || frame.w > 0.0);
        }
        // Read back, it lies the same way, but for the rounding of a share.
        let crop = shares(&own);
        prop_assert!(crop[0] < crop[2] && crop[1] < crop[3], "{crop:?}");
        let (frame, whole) = (own.frame, own.whole);
        let read = Cut::new(own.fit(photo), crop, photo, (frame.w, frame.h)).unwrap();
        // A hundred thousandth of a part this small is a lot of all of it.
        let shares = (crop[2] - crop[0]).min(crop[3] - crop[1]);
        let slack = 0.03 * (whole.w + whole.h) + 1e-4 / shares * (whole.w + whole.h);
        prop_assert!((read.whole.x - (whole.x - frame.x)).abs() < slack, "{own:?} {read:?}");
        prop_assert!((read.whole.w - whole.w).abs() < slack, "{own:?} {read:?}");
    }
}
