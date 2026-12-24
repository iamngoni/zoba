//
//  Zoba
//  border_tests.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for borders.

#![allow(
    clippy::unwrap_used,
    clippy::needless_pass_by_value,
    reason = "tests may be blunt"
)]

use proptest::prelude::*;
use serde_json::{Value as Json, json};

use super::*;
use crate::{
    look::Look,
    shape::rounded,
    testing::{Photo, photo, photo_with},
};

/// A 60 by 60 box in the middle, with a border.
fn boxed(kind: &str, stroke: Json) -> Photo {
    photo(&[json!({"type": kind, "x": 20, "y": 20, "w": 60, "h": 60, "stroke": stroke})])
}

/// Which of the places across the left edge are dark.
fn left(photo: &Photo) -> Vec<usize> {
    (0..50).filter(|x| photo.dark(*x, 50) > 200).collect()
}

#[test]
fn a_border_goes_inside_outside_or_on_the_edge() {
    let with = |align: &str| {
        boxed(
            "rect",
            json!({"paint": "#000000", "width": 4, "align": align}),
        )
    };
    assert_eq!(left(&with("inside")), [20, 21, 22, 23]);
    assert_eq!(left(&with("outside")), [16, 17, 18, 19]);
    assert_eq!(left(&with("center")), [18, 19, 20, 21]);
}

#[test]
fn a_thin_border_on_the_edge_stays_sharp() {
    let photo = boxed(
        "rect",
        json!({"paint": "#000000", "width": 1, "align": "center"}),
    );
    assert_eq!(
        photo.across(50).len(),
        5,
        "white, black, white, black, white"
    );
}

#[test]
fn each_side_can_be_as_thick_as_it_likes() {
    let photo = boxed("rect", json!({"paint": "#000000", "width": [2, 0, 6, 10]}));
    assert_eq!(left(&photo), (20..30).collect::<Vec<_>>());
    assert!(photo.dark(79, 50) == 0, "no right side");
    assert!(photo.dark(50, 21) > 250 && photo.dark(50, 22) == 0);
    assert!(photo.dark(50, 74) > 250 && photo.dark(50, 73) == 0);
}

#[test]
fn children_lie_over_a_border_unless_they_are_clipped() {
    let card = |clip: bool| {
        photo(&[json!({
            "type": "frame", "x": 20, "y": 20, "w": 60, "h": 60, "clip": clip, "layout": "free",
            "stroke": {"paint": "#0000FF", "width": 8, "align": "center"},
            "children": [{"type": "rect", "w": 60, "h": 30, "fill": "#FF0000"}],
        })])
    };
    let open = card(false);
    assert!(open.is((50, 18), "#0000FF") && open.is((50, 22), "#FF0000"));
    let framed = card(true);
    assert!(framed.is((50, 18), "#0000FF") && framed.is((50, 22), "#0000FF"));
    assert!(framed.is((50, 30), "#FF0000"));
}

#[test]
fn a_small_circle_keeps_its_size_wherever_it_is() {
    let dot = |x: f64| {
        let photo = photo(&[json!({
            "type": "ellipse", "x": x, "y": 20.3, "w": 12, "h": 12, "fill": "#000000",
            "stroke": {"paint": "#000000", "width": 1.6, "align": "center"},
        })]);
        let ink: u32 = (0..60)
            .flat_map(|x| (0..60).map(move |y| (x, y)))
            .map(|(x, y)| u32::from(photo.dark(x, y)))
            .sum();
        f64::from(ink) / 255.0
    };
    // Soft edges make it a little lighter. A pixel more all round would be 8.
    let area = std::f64::consts::PI * 6.8 * 6.8;
    for x in [20.0, 20.2, 20.5, 20.8] {
        assert!((dot(x) - area).abs() < 5.0, "{} is not {area}", dot(x));
    }
}

#[test]
fn a_border_thicker_than_its_box_fills_it() {
    let photo = boxed(
        "rect",
        json!({"paint": "#000000", "width": 90, "align": "inside"}),
    );
    assert!(photo.dark(50, 50) > 250 && photo.dark(15, 50) == 0);
}

#[test]
fn a_border_of_nothing_is_not_drawn() {
    let photo = boxed("rect", json!({"paint": "#000000", "width": 0}));
    assert_eq!(photo.across(50).len(), 1);
}

#[test]
fn an_ellipse_has_the_same_border_all_the_way_round() {
    let photo = boxed(
        "ellipse",
        json!({"paint": "#000000", "width": 6, "align": "inside"}),
    );
    assert_eq!(left(&photo), (20..26).collect::<Vec<_>>());
    assert!(photo.dark(50, 22) > 250 && photo.dark(50, 30) == 0);
}

#[test]
fn a_flat_ellipse_has_the_same_border_all_the_way_round() {
    let look = Look {
        snap: false,
        ..Look::default()
    };
    for (align, middle) in [("inside", -4.0), ("center", 0.0), ("outside", 4.0)] {
        let layer = json!({"type": "ellipse", "x": 32, "y": 18, "w": 36, "h": 64,
            "stroke": {"paint": "#000000", "width": 8, "align": align}});
        let photo = photo_with(&[layer], 4.0, &look);
        for step in 0..24 {
            let (sin, cos) = (f64::from(step) * std::f64::consts::TAU / 24.0).sin_cos();
            // Straight out from the ellipse, and how much of the way is dark.
            let long = f64::hypot(32.0 * cos, 18.0 * sin);
            let (across, down) = (32.0 * cos / long, 18.0 * sin / long);
            let dark: f64 = (-100..=100)
                .map(|away| {
                    let away = middle + f64::from(away) / 10.0;
                    let x = 50.0 + 18.0 * cos + across * away;
                    let y = 50.0 + 32.0 * sin + down * away;
                    #[expect(
                        clippy::cast_possible_truncation,
                        clippy::cast_sign_loss,
                        reason = "a place in the picture"
                    )]
                    let (x, y) = ((x * 4.0) as usize, (y * 4.0) as usize);
                    f64::from(photo.dark(x, y)) / 2550.0
                })
                .sum();
            assert!((dark - 8.0).abs() < 0.25, "{align}, {step}: {dark}");
        }
    }
}

#[test]
fn borders_follow_paths_too() {
    let square = |align: &str| {
        photo(&[json!({"type": "path", "x": 20, "y": 20, "w": 60, "h": 60,
            "d": "M0 0 H10 V10 H0 Z", "stroke": {"paint": "#000000", "width": 4, "align": align}})])
    };
    assert_eq!(left(&square("inside")), [20, 21, 22, 23]);
    assert_eq!(left(&square("outside")), [16, 17, 18, 19]);
    assert_eq!(left(&square("center")), [18, 19, 20, 21]);
}

#[test]
fn an_open_line_has_no_inside() {
    let line = |align: &str| {
        photo(&[
            json!({"type": "path", "x": 0, "y": 50, "w": 100, "d": "M0 0 H10",
            "stroke": {"paint": "#000000", "width": 4, "align": align}}),
        ])
    };
    for align in ["inside", "outside", "center"] {
        let photo = line(align);
        let dark: Vec<_> = (0..100).filter(|y| photo.dark(50, *y) > 200).collect();
        assert_eq!(dark, [48, 49, 50, 51], "{align}");
    }
}

#[test]
fn a_line_ends_as_it_is_told() {
    let line = |cap: &str| {
        photo(&[
            json!({"type": "path", "x": 30, "y": 50, "w": 40, "d": "M0 0 H10",
            "stroke": {"paint": "#000000", "width": 20, "cap": cap}}),
        ])
    };
    assert!(line("butt").dark(25, 50) == 0);
    assert!(line("round").dark(25, 50) > 250 && line("round").dark(21, 42) == 0);
    assert!(line("square").dark(21, 42) > 250);
}

#[test]
fn dashes_meet_at_every_corner() {
    let photo = boxed(
        "rect",
        json!({"paint": "#000000", "width": 2, "align": "inside", "dash": [7, 5]}),
    );
    for corner in [(20, 20), (79, 20), (20, 79), (79, 79)] {
        assert!(photo.dark(corner.0, corner.1) > 200, "{corner:?}");
    }
    let gaps = (20..80).filter(|x| photo.dark(*x, 20) < 50).count();
    assert!((15..35).contains(&gaps), "{gaps}");
    // Both halves of a side are the same.
    let side: Vec<_> = (20..80).map(|x| photo.dark(x, 20) > 128).collect();
    let back: Vec<_> = side.iter().rev().copied().collect();
    assert_eq!(side, back);
}

#[test]
fn dashes_go_round_corners() {
    let photo = photo(&[
        json!({"type": "rect", "x": 20, "y": 20, "w": 60, "h": 60, "radius": 30,
        "stroke": {"paint": "#000000", "width": 4, "align": "inside", "dash": [6, 6]}}),
    ]);
    assert!(photo.dark(21, 21) == 0, "nothing in the corner of the box");
    let round = (0..360)
        .map(|turn| {
            let (sin, cos) = f64::from(turn).to_radians().sin_cos();
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "it is inside the picture"
            )]
            let at = |part: f64| (50.0 + part * 28.0) as usize;
            photo.dark(at(cos), at(sin)) > 128
        })
        .collect::<Vec<_>>();
    let changes = round.windows(2).filter(|pair| pair[0] != pair[1]).count();
    assert!((26..=32).contains(&changes), "15 dashes: {changes}");
}

#[test]
fn a_ring_starts_on_the_right_and_is_as_long_as_it_says() {
    let quarter = std::f64::consts::PI * 25.0 / 2.0;
    for dash in [json!([quarter, 1000]), json!([quarter, 1000, 0])] {
        let ring = photo(&[
            json!({"type": "ellipse", "x": 20, "y": 20, "w": 60, "h": 60,
            "stroke": {"paint": "#000000", "width": 10, "align": "inside", "dash": dash}}),
        ]);
        assert!(
            ring.dark(74, 52) == 255 && ring.dark(52, 74) == 255,
            "{dash}"
        );
        assert!(ring.dark(67, 67) == 255, "on the way down");
        assert!(ring.dark(74, 47) == 0 && ring.dark(47, 74) == 0, "{dash}");
        assert!(ring.dark(32, 32) == 0 && ring.dark(67, 32) == 0, "{dash}");
    }
}

#[test]
fn dashes_do_not_pile_up_at_corners() {
    for cap in ["butt", "square", "round"] {
        for join in ["miter", "round"] {
            let photo = boxed(
                "rect",
                json!({"paint": "#00000080", "width": [6, 6, 0, 6], "cap": cap, "join": join,
                    "dash": [8, 14]}),
            );
            let all = (0..100).flat_map(|x| (0..100).map(move |y| (x, y)));
            let darkest = all.map(|(x, y)| photo.dark(x, y)).max().unwrap();
            assert!((126..=129).contains(&darkest), "{cap} {join}: {darkest}");
            assert!(photo.dark(50, 79) == 0, "no bottom side");
            let corner = photo.dark(20, 20) > 120;
            assert_eq!(corner, join == "miter" || cap == "square", "{cap} {join}");
        }
    }
}

#[test]
fn dots_are_whole_at_corners() {
    let photo = boxed(
        "rect",
        json!({"paint": "#000000", "width": 8, "cap": "round", "dash": [0, 13]}),
    );
    for (x, y) in [(24, 24), (75, 24), (75, 75), (24, 75), (50, 24), (24, 50)] {
        assert!(photo.dark(x, y) == 255, "a dot at {x}, {y}");
    }
    assert!(photo.dark(20, 20) == 0 && photo.dark(30, 24) == 0);
}

#[test]
fn uneven_dashes_stay_inside_round_corners() {
    let photo = photo(&[
        json!({"type": "rect", "x": 20, "y": 20, "w": 60, "h": 60, "radius": 20,
        "stroke": {"paint": "#000000", "width": [6, 2, 2, 2], "dash": [30, 1]}}),
    ]);
    assert!(photo.dark(22, 22) == 0 && photo.dark(50, 25) == 255);
}

#[test]
fn dashes_make_sense_of_any_lengths() {
    assert_eq!(dashes(&[], 100.0, true), None);
    assert_eq!(dashes(&[0.0, 0.0], 100.0, true), None);
    assert_eq!(dashes(&[0.001, 0.001], 100.0, true), None, "too small");
    assert_eq!(
        dashes(&[3.0], 100.0, false),
        Some((vec![3.0, 3.0], 0.0)),
        "one length is both dash and gap"
    );
    let three = dashes(&[1.0, 2.0, 3.0], 100.0, false);
    assert_eq!(three.map(|(dashes, _)| dashes.len()), Some(6));
    assert!(dashes(&[3.0, 3.0], 0.0, true).is_some());
    assert_eq!(cuts(&[0.0], 50.0), [(0.0, 50.0)]);
}

proptest! {
    #![proptest_config(zoba_file::testing::config(256))]

    #[test]
    fn a_whole_number_of_dashes_fits(
        dash in 0.5_f32..20.0, gap in 0.5_f32..20.0, length in 1.0_f32..500.0,
    ) {
        let cuts = cuts(&[dash, gap], length);
        prop_assert!(cuts[0].0 == 0.0 && (cuts[cuts.len() - 1].1 - length).abs() < 0.001);
        let (first, last) = (cuts[0], cuts[cuts.len() - 1]);
        prop_assert!((first.1 - (last.1 - last.0)).abs() < 0.05, "the same at both ends");
        let (dashes, phase) = dashes(&[dash, gap], length, true).unwrap();
        let times = length / (dashes[0] + dashes[1]);
        prop_assert!((times - times.round()).abs() < 0.01 && times > 0.9);
        prop_assert!((phase - dashes[0] / 2.0).abs() < 0.001);
        prop_assert!((dashes[0] / dashes[1] - dash / gap).abs() < 0.01);
    }

    #[test]
    fn a_band_is_as_thick_as_it_was_asked_to_be(
        w in 20.0_f64..200.0, h in 20.0_f64..200.0, radius in 0.0_f32..60.0,
        width in 0.5_f64..9.0, place in 0_usize..3,
    ) {
        let align = [StrokeAlign::Inside, StrokeAlign::Center, StrokeAlign::Outside][place];
        let border = Border {
            fills: Vec::new(),
            width: Sides::all(width),
            align,
            cap: Cap::Butt,
            join: Join::Miter,
            dash: Vec::new(),
        };
        let shape = rounded(w, h, [radius; 4]);
        let (outer, inner) = band(&shape, &border, None);
        let (outer, inner) = (outer.rect(), inner.rect());
        prop_assert!((inner.left - outer.left - px(width)).abs() < 0.01);
        prop_assert!((outer.bottom - inner.bottom - px(width)).abs() < 0.01);
        let out = -outer.left / px(width);
        let wanted = [0.0, 0.5, 1.0][place];
        prop_assert!((out - wanted).abs() < 0.01, "{out}");
    }
}

#[test]
fn a_border_as_a_shape_looks_the_same() {
    let boxes = [
        Outline::Box(rounded(60.0, 60.0, [0.0; 4])),
        Outline::Box(rounded(60.0, 60.0, [20.0, 4.0, 12.0, 0.0])),
        Outline::Box(RRect::new_oval(SkRect::from_wh(60.0, 60.0))),
        Outline::Box(RRect::new_oval(SkRect::from_wh(60.0, 36.0))),
        {
            let mut star = PathBuilder::new();
            star.move_to((0.0, 60.0));
            star.line_to((30.0, 0.0));
            star.line_to((60.0, 60.0));
            star.close();
            star.detach().into()
        },
        Outline::Path {
            path: Path::line((0.0, 5.0), (60.0, 55.0)),
            open: true,
        },
    ];
    let widths = [
        Sides::all(6.0),
        Sides {
            top: 2.0,
            right: 8.0,
            bottom: 4.0,
            left: 0.0,
        },
    ];
    let aligns = [
        StrokeAlign::Inside,
        StrokeAlign::Center,
        StrokeAlign::Outside,
    ];
    for (at, outline) in boxes.iter().enumerate() {
        for width in widths {
            for align in aligns {
                for dash in [vec![], vec![8.0, 5.0]] {
                    let border = Border {
                        fills: [zoba_doc::Fill::from(zoba_file::Color::BLACK)].into(),
                        width,
                        align,
                        dash: dash.clone(),
                        cap: Cap::Butt,
                        join: Join::Miter,
                    };
                    let mut ink = Paint::default();
                    ink.set_anti_alias(true);
                    let drawn =
                        sketch(&|canvas| draw(canvas, outline, &border, &[ink.clone()], None));
                    let filled = sketch(&|canvas| {
                        canvas.draw_path(&shape(outline, &border, None).unwrap(), &ink);
                    });
                    let differ = (0..100 * 100)
                        .filter(|at| {
                            drawn
                                .dark(at % 100, at / 100)
                                .abs_diff(filled.dark(at % 100, at / 100))
                                > 90
                        })
                        .count();
                    assert!(
                        differ < 12,
                        "shape {at}, {align:?}, {dash:?}: {differ} pixels"
                    );
                }
            }
        }
    }
}

/// Draws with the middle of a page of 100 by 100 as the start.
fn sketch(draw: &dyn Fn(&Canvas)) -> Photo {
    let mut surface = skia_safe::surfaces::raster_n32_premul((100, 100)).unwrap();
    let canvas = surface.canvas();
    canvas.clear(skia_safe::Color::WHITE);
    canvas.translate((20.0, 20.0));
    draw(canvas);
    crate::testing::develop(&surface.image_snapshot())
}

#[test]
fn a_border_of_nothing_has_no_shape() {
    let border = Border {
        fills: Vec::new(),
        width: Sides::all(0.0),
        align: StrokeAlign::Center,
        dash: Vec::new(),
        cap: Cap::Butt,
        join: Join::Miter,
    };
    assert!(shape(&Outline::Box(rounded(60.0, 60.0, [0.0; 4])), &border, None).is_none());
}
