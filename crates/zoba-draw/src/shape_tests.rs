//
//  Zoba
//  shape_tests.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for outlines.

#![allow(
    clippy::unwrap_used,
    clippy::needless_pass_by_value,
    reason = "tests may be blunt"
)]

use proptest::prelude::*;
use serde_json::json;

use super::*;
use crate::testing::photo;

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.05
}

#[test]
fn a_ring_has_a_hole_and_an_arc_has_ends() {
    let ring =
        photo(&[json!({"type": "ellipse", "w": 100, "h": 100, "hole": 0.5, "fill": "#FF0000"})]);
    assert!(ring.is((50, 50), "#FFFFFF") && ring.is((50, 10), "#FF0000"));
    let slice =
        photo(&[json!({"type": "ellipse", "w": 100, "h": 100, "arc": [0, 90], "fill": "#FF0000"})]);
    assert!(slice.is((70, 70), "#FF0000"), "clockwise from the right");
    assert!(slice.is((30, 70), "#FFFFFF") && slice.is((70, 30), "#FFFFFF"));
    let arc = photo(&[
        json!({"type": "ellipse", "w": 100, "h": 100, "arc": [0, -90], "hole": 0.5,
        "fill": "#FF0000"}),
    ]);
    assert!(arc.is((77, 23), "#FF0000") && arc.is((58, 42), "#FFFFFF"));
    assert!(arc.is((77, 77), "#FFFFFF"));
}

#[test]
fn a_polygon_points_up() {
    let triangle = polygon(100.0, 100.0, 3, 0.0);
    assert!(near(triangle.bounds().top, 0.0) && near(triangle.bounds().bottom, 75.0));
    assert!(triangle.contains((50.0, 5.0)) && !triangle.contains((20.0, 10.0)));
    let round = polygon(100.0, 100.0, 3, 10.0);
    assert!(!round.contains((50.0, 2.0)) && round.contains((50.0, 50.0)));
    assert!(
        polygon(100.0, 100.0, 2, 0.0).is_empty(),
        "two sides make nothing"
    );
}

#[test]
fn a_path_fills_its_box() {
    let mut shapes = Shapes::default();
    let node = |view: Option<[f32; 4]>, data: &str| {
        let shape = Shape::Path {
            data: data.into(),
            view,
            rule: FillRule::Nonzero,
        };
        let path = "abcd1234".parse().unwrap();
        let mut node = Node::new(path, "Path", shape);
        node.rect = zoba_doc::Rect::new(5.0, 5.0, 40.0, 20.0);
        node
    };
    let square = "M10 10 H20 V20 H10 Z";
    let own = shapes.outline(&node(None, square)).unwrap().bounds();
    assert_eq!(own, SkRect::from_wh(40.0, 20.0));
    let part = shapes
        .outline(&node(Some([0.0, 0.0, 20.0, 20.0]), square))
        .unwrap();
    assert_eq!(part.bounds(), SkRect::new(20.0, 10.0, 40.0, 20.0));
    let line = shapes.outline(&node(None, "M0 5 H80")).unwrap();
    assert_eq!(line.bounds(), SkRect::new(0.0, 0.0, 40.0, 0.0));
    assert!(matches!(line, Outline::Path { open: true, .. }));
    assert!(matches!(part, Outline::Path { open: false, .. }));
    assert!(shapes.outline(&node(None, "nonsense")).is_none());
    assert!(shapes.outline(&node(None, "")).is_none());
}

#[test]
fn a_path_can_leave_holes_where_it_overlaps() {
    let star = "M0 0 H100 V100 H0 Z M25 25 H75 V75 H25 Z";
    let with = |rule: &str| {
        photo(&[
            json!({"type": "path", "w": 100, "h": 100, "d": star, "rule": rule,
            "fill": "#FF0000"}),
        ])
    };
    assert!(with("nonzero").is((50, 50), "#FF0000"));
    assert!(with("evenodd").is((50, 50), "#FFFFFF"));
}

#[test]
fn a_path_that_ends_where_it_starts_is_closed() {
    let mut shapes = Shapes::default();
    let mut open = |data: &str| shapes.parse(data).unwrap().open;
    assert!(open("M0 0 L10 0 L10 10"));
    assert!(!open("M0 0 L10 0 L10 10 L0 0"));
    assert!(!open("M0 0 L10 0 L10 10 z"));
}

#[test]
fn paths_are_read_once_and_not_kept_for_ever() {
    let mut shapes = Shapes::default();
    for size in 0..KEPT + 5 {
        shapes.parsed.insert(format!("{size}").into(), None);
    }
    assert!(shapes.bounds("M0 0 H10 V10 Z").is_some());
    assert_eq!(shapes.parsed.len(), 1);
}

#[test]
fn a_box_grows_with_its_corners() {
    let shape = rounded(100.0, 50.0, [10.0, 0.0, 10.0, 0.0]);
    let bigger = grown(&shape, Sides::all(5.0));
    assert_eq!(*bigger.rect(), SkRect::new(-5.0, -5.0, 105.0, 55.0));
    assert!(near(bigger.radii_ref()[0].x, 15.0));
    assert!(near(bigger.radii_ref()[1].x, 0.0), "sharp ones stay sharp");
    let smaller = grown(&shape, Sides::all(-12.0));
    assert!(near(smaller.radii_ref()[0].x, 0.0));
    let nothing = grown(&shape, Sides::all(-80.0));
    assert!(nothing.is_empty() && near(nothing.rect().left, 50.0));
}

#[test]
fn only_an_upright_canvas_has_pixels_to_line_up_with() {
    let mut surface = skia_safe::surfaces::raster_n32_premul((10, 10)).unwrap();
    let canvas = surface.canvas();
    assert!(Pixels::of(canvas).is_some());
    canvas.rotate(10.0, None);
    assert!(Pixels::of(canvas).is_none());
}

#[test]
fn only_straight_sides_are_lined_up_with_the_pixels() {
    let pixels = Pixels {
        scale: (1.0, 1.0),
        shift: (0.0, 0.0),
    };
    let snap = |radii: [f32; 4]| {
        let rect = SkRect::from_xywh(0.4, 0.4, 60.0, 20.0);
        let radii = radii.map(|radius| Vector::new(radius, radius));
        *pixels.snap(&RRect::new_rect_radii(rect, &radii)).rect()
    };
    assert_eq!(snap([0.0; 4]), SkRect::new(0.0, 0.0, 60.0, 20.0));
    assert_eq!(snap([4.0; 4]), SkRect::new(0.0, 0.0, 60.0, 20.0));
    let pill = snap([10.0; 4]);
    assert_eq!(
        pill,
        SkRect::new(0.4, 0.0, 60.4, 20.0),
        "its ends are round"
    );
    let tab = snap([10.0, 0.0, 0.0, 10.0]);
    assert_eq!(tab, SkRect::new(0.4, 0.0, 60.0, 20.0));
}

proptest! {
    #![proptest_config(zoba_file::testing::config(256))]

    #[test]
    fn snapping_moves_a_side_by_half_a_pixel_at_most(
        x in -500.0_f32..500.0, y in -500.0_f32..500.0,
        w in 0.0_f32..300.0, h in 0.0_f32..300.0,
        scale in 0.1_f32..8.0, shift in -50.0_f32..50.0,
    ) {
        let pixels = Pixels { scale: (scale, scale), shift: (shift, shift) };
        let rect = SkRect::from_xywh(x, y, w, h);
        let snap = |rect: SkRect| *pixels.snap(&RRect::new_rect(rect)).rect();
        let snapped = snap(rect);
        let sides = |rect: SkRect| [rect.left, rect.top, rect.right, rect.bottom];
        for (before, after) in sides(rect).into_iter().zip(sides(snapped)) {
            prop_assert!((before - after).abs() * scale <= 0.51);
        }
        if w * scale >= 1.0 && h * scale >= 1.0 {
            let edge = snapped.left * scale + shift;
            prop_assert!((edge - edge.round()).abs() < 0.01, "{edge}");
            prop_assert!(snapped.width() > 0.0);
        }
        // Boxes that touch still touch.
        let next = SkRect::from_xywh(rect.right, y, 20.0 / scale, h);
        if w * scale >= 1.0 && h * scale >= 1.0 {
            prop_assert!((snap(next).left - snapped.right).abs() * scale < 0.01);
        }
    }

    #[test]
    fn snapping_keeps_circles_round(
        x in -50.0_f32..50.0, y in -50.0_f32..50.0, side in 0.5_f32..60.0,
        scale in 0.5_f32..4.0,
    ) {
        let pixels = Pixels { scale: (scale, scale), shift: (0.3, 0.7) };
        let circle = RRect::new_oval(SkRect::from_xywh(x, y, side, side));
        prop_assert_eq!(pixels.snap(&circle), circle);
    }

    #[test]
    fn a_rounded_polygon_stays_inside_the_sharp_one(
        sides in 3_u32..12, round in 0.0_f32..60.0,
    ) {
        let sharp = polygon(100.0, 80.0, sides, 0.0);
        let soft = polygon(100.0, 80.0, sides, round);
        prop_assert!(soft.contains((50.0, 40.0)));
        let outside = soft.op(&sharp, skia_safe::PathOp::Difference).unwrap();
        let spill = outside.compute_tight_bounds();
        prop_assert!(spill.width().min(spill.height()) < 0.5, "{spill:?}");
    }
}
