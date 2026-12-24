//
//  Zoba
//  ramp_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for where the colours of gradients go.

use proptest::{prelude::*, test_runner::RngSeed};
use zoba_file::Bind;

use super::*;

const SIZE: (f64, f64) = (200.0, 100.0);

fn point(x: f64, y: f64) -> Point {
    [real(x), real(y)]
}

fn line(from: (f64, f64), to: (f64, f64), stretch: bool) -> PaintKind {
    PaintKind::Linear {
        from: point(from.0, from.1),
        to: point(to.0, to.1),
        stretch,
        stops: Vec::new(),
    }
}

fn rings(at: (f64, f64), size: (f64, f64), angle: f64, stretch: bool) -> PaintKind {
    PaintKind::Radial {
        at: point(at.0, at.1),
        size: point(size.0, size.1),
        angle: Real::clamped(angle),
        stretch,
        stops: Vec::new(),
    }
}

fn round(at: (f64, f64), size: Option<(f64, f64)>, angle: f64, stretch: bool) -> PaintKind {
    PaintKind::Angular {
        at: point(at.0, at.1),
        size: size.map(|(w, h)| point(w, h)),
        angle: Real::clamped(angle),
        stretch,
        stops: Vec::new(),
    }
}

fn ramp(paint: &PaintKind) -> Ramp {
    Ramp::new(paint, SIZE).unwrap()
}

fn is_close(one: Place, other: Place) -> bool {
    (one.0 - other.0).hypot(one.1 - other.1) < 0.05
}

fn at(ramp: &Ramp, knob: Knob) -> Place {
    let knobs = ramp.knobs();
    knobs.iter().find(|(own, _)| *own == knob).unwrap().1
}

#[test]
fn gradients_go_where_they_are_drawn() {
    let own = ramp(&line((0.0, 0.5), (1.0, 0.5), false));
    assert_eq!(
        own.knobs(),
        [(Knob::From, (0.0, 50.0)), (Knob::To, (200.0, 50.0))]
    );
    assert_eq!(own.place(0.25), (50.0, 50.0));
    assert_eq!(own.along((60.0, 90.0)), 0.3);
    assert_eq!(own.along((-60.0, 90.0)), 0.0);
    assert!(own.edge().is_none());

    let own = ramp(&rings((0.5, 0.5), (0.5, 1.0), 90.0, false));
    assert!(is_close(at(&own, Knob::Middle), (100.0, 50.0)));
    assert!(is_close(at(&own, Knob::To), (100.0, 100.0)), "{own:?}");
    assert!(is_close(at(&own, Knob::Side), (50.0, 50.0)));
    let edge = own.edge().unwrap().bounds().unwrap();
    assert!(is_close((edge.x, edge.y), (50.0, 0.0)), "{edge:?}");
    assert!(is_close((edge.w, edge.h), (100.0, 100.0)), "{edge:?}");

    // The first colour is at the top, and they go clockwise.
    let own = ramp(&round((0.5, 0.5), None, 0.0, false));
    assert!(is_close(own.place(0.0), (100.0, 10.0)));
    assert!(is_close(own.place(0.25), (140.0, 50.0)));
    assert!((own.along((100.0, 90.0)) - 0.5).abs() < 1e-9);
    assert_eq!(own.knobs().len(), 2, "a circle has no other side");
    let own = ramp(&round((0.5, 0.5), Some((1.0, 1.0)), 0.0, true));
    assert!(is_close(at(&own, Knob::Side), (200.0, 50.0)));
    assert!(is_close(at(&own, Knob::To), (100.0, 0.0)));

    let plain = PaintKind::Solid(Bind::Is(Color::BLACK));
    assert!(Ramp::new(&plain, SIZE).is_none());
}

#[test]
fn a_gradient_turns_in_even_steps() {
    let own = ramp(&line((0.0, 0.0), (0.5, 0.0), false));
    let now = own.moved(Knob::To, (90.0, 85.0), Some(45.0));
    let (x, y) = at(&now, Knob::To);
    assert!(
        (x - y).abs() < 1e-6 && (now.angle() - 45.0).abs() < 1e-6,
        "{x} {y}"
    );
    let now = own.moved(Knob::From, (102.0, 60.0), Some(45.0));
    assert!((at(&now, Knob::From).0 - 100.0).abs() < 1e-6);
    let own = ramp(&round((0.5, 0.5), None, 0.0, false));
    let now = own.moved(Knob::To, (190.0, 52.0), Some(15.0));
    assert_eq!(now.angle(), 90.0);
    let own = ramp(&rings((0.5, 0.5), (0.5, 0.5), 0.0, false));
    let now = own.moved(Knob::To, (102.0, 90.0), Some(15.0));
    assert_eq!(now.angle(), 90.0);
}

#[test]
fn a_layer_without_a_width_is_no_trouble() {
    for paint in [
        line((0.0, 0.0), (1.0, 1.0), true),
        rings((0.5, 0.5), (1.0, 1.0), 20.0, false),
        round((0.5, 0.5), Some((1.0, 1.0)), 20.0, false),
    ] {
        let own = Ramp::new(&paint, (0.0, 40.0)).unwrap();
        for (knob, _) in own.knobs() {
            let mut now = paint.clone();
            own.moved(knob, (3.0, 9.0), None).write(&mut now);
            let ramp = Ramp::new(&now, (0.0, 40.0)).unwrap();
            assert!(ramp.along((1.0, 2.0)).is_finite());
        }
    }
}

#[test]
fn a_new_colour_is_what_was_there() {
    let stop = |color: &str, at: f32| GradientStop {
        color: color.parse().unwrap(),
        at,
    };
    let stops = [stop("#FF0000", 0.25), stop("#0000FF", 0.75)];
    let at = |along: f64| color_at(&stops, along).to_string();
    assert_eq!(at(0.0), "#FF0000");
    assert_eq!(at(0.5), "#800080");
    assert_eq!(at(0.9), "#0000FF");
    assert_eq!(color_at(&[], 0.5), Color::BLACK);
    // What fades to nothing keeps its colour on the way.
    let stops = [stop("#FF000000", 1.0), stop("#FF0000", 0.0)];
    assert_eq!(color_at(&stops, 0.5).to_string(), "#FF000080");
}

fn paint() -> impl Strategy<Value = PaintKind> {
    let share = || (-0.5..1.5_f64, -0.5..1.5_f64);
    let size = || (0.2..2.0_f64, 0.2..2.0_f64);
    prop_oneof![
        (share(), share(), any::<bool>())
            .prop_filter("a line", |(from, to, _)| (from.0 - to.0)
                .hypot(from.1 - to.1)
                > 0.1)
            .prop_map(|(from, to, stretch)| line(from, to, stretch)),
        (share(), size(), 0.0..360.0_f64, any::<bool>())
            .prop_map(|(at, size, angle, stretch)| rings(at, size, angle, stretch)),
        (
            share(),
            prop::option::of(size()),
            0.0..360.0_f64,
            any::<bool>()
        )
            .prop_map(|(at, size, angle, stretch)| round(at, size, angle, stretch)),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig {
        rng_seed: RngSeed::Fixed(24),
        cases: 400,
        ..ProptestConfig::default()
    })]

    #[test]
    fn every_place_is_as_far_along_as_it_should_be(paint in paint(), along in 0.01..0.99_f64) {
        let own = ramp(&paint);
        let found = own.along(own.place(along));
        prop_assert!((found - along).abs() < 1e-6, "{found}");
        // The line that is drawn goes through all of them.
        let near = own.line().nearest(own.place(along), 0.5);
        prop_assert!(near.is_some());
    }

    #[test]
    fn a_handle_goes_where_it_is_put(paint in paint(), which in 0..3_usize, to in (-50.0..250.0_f64, -50.0..150.0_f64)) {
        let own = ramp(&paint);
        let knobs = own.knobs();
        let (knob, _) = knobs[which % knobs.len()];
        let now = own.moved(knob, to, None);
        let there = at(&now, knob);
        if knob == Knob::Side {
            // It only goes in and out.
            let middle = at(&own, Knob::Middle);
            prop_assert!(is_close(middle, at(&now, Knob::Middle)));
            prop_assert!(is_close(at(&own, Knob::To), at(&now, Knob::To)));
        } else {
            prop_assert!(is_close(there, to), "{knob:?} {there:?} {to:?}");
        }
        // What is written down is what was shown.
        let mut written = paint.clone();
        now.write(&mut written);
        let read = ramp(&written);
        let is_circle = matches!(&written, PaintKind::Angular { size: None, .. });
        for ((knob, one), (_, other)) in read.knobs().into_iter().zip(now.knobs()) {
            let is_direction = is_circle && knob == Knob::To;
            prop_assert!(is_direction || is_close(one, other), "{knob:?} {one:?} {other:?}");
        }
        prop_assert!((read.angle() - now.angle()).abs() < 0.1);
    }
}
