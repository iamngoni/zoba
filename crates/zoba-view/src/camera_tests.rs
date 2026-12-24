//
//  Zoba
//  camera_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use proptest::{prelude::*, test_runner::RngSeed};
use zoba_doc::Rect;

use crate::Camera;

const SIZE: (f64, f64) = (1000.0, 600.0);

fn near(a: (f64, f64), b: (f64, f64)) -> bool {
    (a.0 - b.0).abs() < 1e-6 && (a.1 - b.1).abs() < 1e-6
}

#[test]
fn it_shows_a_part_of_the_page() {
    let camera = Camera {
        x: 100.0,
        y: 50.0,
        zoom: 2.0,
    };
    assert_eq!(camera.seen(SIZE), Rect::new(100.0, 50.0, 500.0, 300.0));
    assert_eq!(camera.canvas((110.0, 60.0)), (20.0, 20.0));
    assert_eq!(camera.page((20.0, 20.0)), (110.0, 60.0));
    let on_canvas = camera.on_canvas(&Rect::new(110.0, 60.0, 5.0, 6.0));
    assert_eq!(on_canvas, Rect::new(20.0, 20.0, 10.0, 12.0));
}

#[test]
fn it_fits_something_in_the_middle() {
    let wide = Camera::on(&Rect::new(0.0, 0.0, 2000.0, 100.0), SIZE, 50.0, 1.0);
    assert!((wide.zoom - 0.45).abs() < 1e-9);
    assert!(near(wide.canvas((1000.0, 50.0)), (500.0, 300.0)));
    // Small things aren't blown up.
    let small = Camera::on(&Rect::new(10.0, 10.0, 20.0, 20.0), SIZE, 50.0, 1.0);
    assert!((small.zoom - 1.0).abs() < 1e-9);
    // A line, and a window too small for the margin.
    let line = Camera::on(&Rect::new(0.0, 0.0, 100.0, 0.0), SIZE, 50.0, 4.0);
    assert!((line.zoom - 4.0).abs() < 1e-9);
    let tiny = Camera::on(&Rect::new(0.0, 0.0, 100.0, 100.0), (60.0, 60.0), 50.0, 1.0);
    assert!((tiny.zoom - 0.3).abs() < 1e-9);
}

#[test]
fn it_moves_only_as_far_as_it_has_to() {
    let camera = Camera::default();
    let show = |area: Rect| camera.showing(&area, SIZE, 10.0);
    assert_eq!(show(Rect::new(20.0, 20.0, 100.0, 100.0)), camera);
    let right = show(Rect::new(1100.0, 20.0, 100.0, 100.0));
    assert_eq!((right.x, right.y), (210.0, 0.0));
    let above = show(Rect::new(20.0, -300.0, 100.0, 100.0));
    assert_eq!((above.x, above.y), (0.0, -310.0));
    // Too wide to fit, so it starts at its left.
    let wide = show(Rect::new(300.0, 0.0, 5000.0, 10.0));
    assert_eq!((wide.x, wide.y), (290.0, -10.0));
}

#[test]
fn it_keeps_away_from_impossible_zooms() {
    let camera = Camera::default();
    assert!((camera.zoomed(0.0, (0.0, 0.0)).zoom - Camera::LEAST).abs() < 1e-9);
    assert!((camera.zoomed(1e9, (0.0, 0.0)).zoom - Camera::MOST).abs() < 1e-9);
    assert_eq!(camera.zoomed(f64::NAN, (0.0, 0.0)), camera);
}

prop_compose! {
    fn cameras()(x in -9e4..9e4, y in -9e4..9e4, zoom in 0.01..256.0) -> Camera {
        Camera { x, y, zoom }
    }
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 500,
        rng_seed: RngSeed::Fixed(24),
        ..ProptestConfig::default()
    })]

    #[test]
    fn zooming_leaves_what_is_under_the_pointer(
        camera in cameras(), to in 0.01..256.0, x in 0.0..1000.0, y in 0.0..600.0,
    ) {
        let there = camera.page((x, y));
        let closer = camera.zoomed(to, (x, y));
        let (a, b) = closer.canvas(there);
        prop_assert!((a - x).abs() < 1e-3 && (b - y).abs() < 1e-3);
    }

    #[test]
    fn panning_there_and_back_changes_nothing(
        camera in cameras(), x in -999.0..999.0, y in -999.0..999.0,
    ) {
        let back = camera.panned((x, y)).panned((-x, -y));
        prop_assert!((back.x - camera.x).abs() < 1e-3 && (back.y - camera.y).abs() < 1e-3);
    }

    #[test]
    fn its_way_leads_where_it_says(camera in cameras(), x in -9e4..9e4, y in -9e4..9e4) {
        let (a, b) = camera.canvas((x, y));
        let (c, d) = camera.way().apply(x, y);
        prop_assert!((a - c).abs() < 1e-3 && (b - d).abs() < 1e-3);
    }

    #[test]
    fn a_steady_one_is_on_whole_pixels(camera in cameras(), scale in 1..3_u8) {
        let scale = f64::from(scale);
        let steady = camera.steady(scale);
        let pixels = steady.x * steady.zoom * scale;
        prop_assert!((pixels - pixels.round()).abs() < 1e-4);
        // It moves by half a pixel at most.
        let moved = (steady.x - camera.x) * camera.zoom * scale;
        prop_assert!(moved.abs() < 0.501);
    }

    #[test]
    fn what_it_is_asked_to_show_can_be_seen(
        camera in cameras(), x in -9e4..9e4, y in -9e4..9e4, w in 0.0..1.0, h in 0.0..1.0,
    ) {
        let seen = camera.seen(SIZE);
        let margin = 10.0 / camera.zoom;
        let area = Rect::new(x, y, (seen.w - margin * 2.0) * w, (seen.h - margin * 2.0) * h);
        let after = camera.showing(&area, SIZE, 10.0).seen(SIZE).grown(1e-6 * (1.0 + x.abs()));
        prop_assert!(area.x >= after.x && area.right() <= after.right());
        prop_assert!(area.y >= after.y && area.bottom() <= after.bottom());
    }
}
