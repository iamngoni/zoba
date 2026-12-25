//
//  Zoba
//  trace_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use std::f32::consts::TAU;

use proptest::prelude::*;
use skia_safe::{Color, PaintStyle, PathBuilder, RRect, Rect};
use zoba_file::testing::config;

use super::*;
use crate::testing::{apart, drawn, exact, paint, path, redrawn};

const PAPER: Color = Color::from_rgb(250, 244, 230);
const INK: Color = Color::from_rgb(30, 42, 60);
const LEAF: Color = Color::from_rgb(28, 123, 90);
const SKY: Color = Color::from_rgb(120, 180, 240);

fn whole(picture: &Pixels) -> Traced {
    trace(picture, Care::default())
}

/// Where the lines and curves of a shape end.
fn stops(shape: &Shape) -> Vec<Point> {
    let pieces = shape.outlines.iter().flat_map(|line| &line.pieces);
    pieces.map(Piece::end).collect()
}

fn curves(shape: &Shape) -> usize {
    let pieces = shape.outlines.iter().flat_map(|line| &line.pieces);
    pieces
        .filter(|piece| matches!(piece, Piece::Curve(..)))
        .count()
}

#[test]
fn a_picture_of_nothing_has_no_shapes() {
    assert_eq!(whole(&Pixels::clear(0, 0)).shapes, []);
    assert_eq!(whole(&Pixels::clear(20, 20)).shapes, []);
    let plain = drawn((30, 20), PAPER, |_| {});
    let traced = whole(&plain);
    let [sheet] = traced.shapes.as_slice() else {
        panic!("{traced:?}");
    };
    assert_eq!(sheet.color, [250, 244, 230, 255]);
    assert_eq!(traced.ground, Some([250, 244, 230, 255]));
    assert_eq!(
        *path(&sheet.path(1.0, (0.0, 0.0))).bounds(),
        Rect::from_wh(30.0, 20.0)
    );
}

#[test]
fn a_single_pixel_and_a_line_of_pixels_are_fine() {
    for (width, height) in [(1, 1), (1, 9), (9, 1), (2, 2), (3, 2)] {
        let traced = whole(&drawn((width, height), INK, |_| {}));
        assert_eq!(traced.shapes.len(), 1, "{width} by {height}");
    }
}

#[test]
fn straight_shapes_are_exact() {
    let picture = drawn((120, 90), PAPER, |canvas| {
        canvas.draw_rect(Rect::from_xywh(20.0, 15.5, 60.25, 40.0), &paint(INK));
    });
    let traced = whole(&picture);
    assert_eq!(traced.shapes.len(), 2);
    let shape = &traced.shapes[1];
    assert_eq!(shape.points(), 4, "{}", shape.path(1.0, (0.0, 0.0)));
    let bounds = *path(&shape.path(1.0, (0.0, 0.0))).bounds();
    for (is, want) in [
        (bounds.left, 20.0),
        (bounds.top, 15.5),
        (bounds.right, 80.25),
        (bounds.bottom, 55.5),
    ] {
        assert!((is - want).abs() < 0.05, "{bounds:?}");
    }
}

#[test]
fn round_corners_keep_their_lines_straight() {
    let picture = drawn((200, 140), PAPER, |canvas| {
        let rect = Rect::from_xywh(20.0, 20.0, 160.0, 100.0);
        canvas.draw_rrect(RRect::new_rect_xy(rect, 24.0, 24.0), &paint(LEAF));
    });
    let traced = whole(&picture);
    let shape = &traced.shapes[1];
    assert!(shape.points() <= 12, "{}", shape.path(1.0, (0.0, 0.0)));
    let lines: Vec<&Piece> = shape.outlines[0]
        .pieces
        .iter()
        .filter(|piece| matches!(piece, Piece::Line(_)))
        .collect();
    assert_eq!(lines.len(), 4);
}

#[test]
fn what_shows_through_a_hole_is_cut_out() {
    // A wheel on paper: the paper between its spokes needs no shapes.
    let picture = drawn((160, 160), PAPER, |canvas| {
        let mut line = paint(INK);
        line.set_style(PaintStyle::Stroke).set_stroke_width(8.0);
        canvas.draw_circle((80.0, 80.0), 60.0, &line);
        line.set_stroke_width(4.0);
        canvas.draw_line((20.0, 80.0), (140.0, 80.0), &line);
        canvas.draw_line((80.0, 20.0), (80.0, 140.0), &line);
    });
    let traced = whole(&picture);
    let colors: Vec<[u8; 4]> = traced.shapes.iter().map(|shape| shape.color).collect();
    assert_eq!(colors, [[250, 244, 230, 255], [30, 42, 60, 255]]);
    assert_eq!(traced.shapes[1].outlines.len(), 5);
    // Without the paper, the wheel is all there is.
    let care = Care {
        without_ground: true,
        ..Care::default()
    };
    let bare = trace(&picture, care);
    assert_eq!(bare.shapes, traced.shapes[1..]);
    assert_eq!(bare.ground, Some([250, 244, 230, 255]));
}

#[test]
fn a_hole_is_filled_when_something_else_is_in_it() {
    let picture = drawn((120, 120), PAPER, |canvas| {
        canvas.draw_circle((60.0, 60.0), 50.0, &paint(INK));
        canvas.draw_circle((60.0, 60.0), 30.0, &paint(SKY));
        canvas.draw_circle((60.0, 60.0), 12.0, &paint(PAPER));
    });
    let traced = whole(&picture);
    let count: Vec<usize> = traced
        .shapes
        .iter()
        .map(|shape| shape.outlines.len())
        .collect();
    assert_eq!(count, [1, 1, 1, 1], "every one is whole under the next");
}

#[test]
fn what_one_can_see_through_stays_so() {
    let picture = drawn((120, 120), Color::TRANSPARENT, |canvas| {
        canvas.draw_circle((60.0, 60.0), 50.0, &paint(LEAF));
        let mut eraser = paint(Color::BLACK);
        eraser.set_blend_mode(skia_safe::BlendMode::Clear);
        canvas.draw_circle((60.0, 60.0), 20.0, &eraser);
    });
    let traced = whole(&picture);
    let [ring] = traced.shapes.as_slice() else {
        panic!("{traced:?}");
    };
    assert_eq!((ring.color, ring.outlines.len()), ([28, 123, 90, 255], 2));
    let again = redrawn(&traced, Color::TRANSPARENT);
    assert_eq!((again.at(60, 60)[3], again.at(60, 25)[3]), (0, 255));
}

#[test]
fn a_hole_goes_through_everything_around_it() {
    let picture = drawn((120, 120), Color::TRANSPARENT, |canvas| {
        canvas.draw_circle((60.0, 60.0), 50.0, &paint(LEAF));
        canvas.draw_circle((60.0, 60.0), 35.0, &paint(SKY));
        let mut eraser = paint(Color::BLACK);
        eraser.set_blend_mode(skia_safe::BlendMode::Clear);
        canvas.draw_circle((60.0, 60.0), 15.0, &eraser);
    });
    let again = redrawn(&whole(&picture), Color::TRANSPARENT);
    assert_eq!(again.at(60, 60), [0; 4]);
    assert_eq!((again.at(60, 35)[3], again.at(60, 15)[3]), (255, 255));
}

#[test]
fn what_is_faint_lets_nothing_shine_through() {
    let faint = |alpha: u8| paint(Color::from_argb(alpha, 120, 180, 240));
    let picture = drawn((160, 120), Color::TRANSPARENT, |canvas| {
        canvas.draw_rect(Rect::from_xywh(20.0, 20.0, 100.0, 80.0), &paint(INK));
        for (x, alpha) in [(35.0, 90), (100.0, 150)] {
            let mut faint = faint(alpha);
            faint.set_blend_mode(skia_safe::BlendMode::Src);
            canvas.draw_rect(Rect::from_xywh(x, 40.0, 40.0, 40.0), &faint);
        }
        canvas.draw_circle((55.0, 60.0), 8.0, &paint(LEAF));
    });
    let traced = whole(&picture);
    assert_eq!(traced.shapes.len(), 4);
    let again = redrawn(&traced, Color::TRANSPARENT);
    for (x, y) in [
        (25, 25),
        (40, 45),
        (55, 60),
        (110, 60),
        (135, 60),
        (150, 60),
    ] {
        assert!(apart(again.at(x, y), picture.at(x, y)) < 3, "at {x}, {y}");
    }
    // Along an edge neither goes on under the other.
    for y in 45..75 {
        for x in [101, 102, 118, 119, 121, 122] {
            assert!(apart(again.at(x, y), picture.at(x, y)) < 3, "at {x}, {y}");
        }
    }
}

#[test]
fn thin_lines_stay_whole() {
    for (width, reach) in [(1.6, 3.0), (2.0, 40.0), (3.0, 71.0)] {
        let picture = drawn((100, 100), PAPER, |canvas| {
            let mut line = paint(INK);
            line.set_style(PaintStyle::Stroke).set_stroke_width(width);
            canvas.draw_line((10.0, 12.0), (90.0, 12.0 + reach), &line);
        });
        let traced = whole(&picture);
        let shape = traced.shapes.last().unwrap();
        assert_eq!(shape.outlines.len(), 1, "{width} wide");
        assert!(shape.points() <= 8, "{}", shape.path(1.0, (0.0, 0.0)));
        assert!(
            apart(shape.color, [30, 42, 60, 255]) < 40,
            "{:?}",
            shape.color
        );
    }
}

#[test]
fn few_colors_are_enough_when_asked() {
    let picture = drawn((160, 60), PAPER, |canvas| {
        for (x, color) in [(5.0, INK), (45.0, LEAF), (85.0, SKY), (125.0, Color::RED)] {
            canvas.draw_rect(Rect::from_xywh(x, 10.0, 30.0, 40.0), &paint(color));
        }
    });
    let care = |colors| Care {
        colors: Some(colors),
        ..Care::default()
    };
    let colors = |traced: Traced| {
        let mut all: Vec<_> = traced.shapes.iter().map(|shape| shape.color).collect();
        all.sort_unstable();
        all.dedup();
        all.len()
    };
    assert_eq!(colors(whole(&picture)), 5);
    assert_eq!(colors(trace(&picture, care(3))), 3);
    assert_eq!(colors(trace(&picture, care(1))), 1);
}

#[test]
fn a_photo_becomes_a_poster() {
    // Colours that run into each other everywhere, with some noise.
    let mut picture = Pixels::clear(160, 120);
    let mut dice = fastrand::Rng::with_seed(24);
    for (place, pixel) in picture.data.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let (x, y) = (place % 160, place / 160);
        let noise = || dice.u8(0..14);
        let mut noise = noise;
        let part = |value: usize| u8::try_from(value).unwrap();
        *pixel = [
            part(x) + noise(),
            part(y * 2).saturating_sub(10) + noise(),
            part(usize::midpoint(x, y)) + noise(),
            255,
        ];
    }
    let traced = whole(&picture);
    assert!(
        (4..60).contains(&traced.shapes.len()),
        "{}",
        traced.shapes.len()
    );
    let again = redrawn(&traced, Color::MAGENTA);
    let off: usize = again
        .data
        .iter()
        .zip(&picture.data)
        .map(|(a, b)| usize::from(a.abs_diff(*b)))
        .sum();
    assert!(
        off / picture.data.len() < 14,
        "{}",
        off / picture.data.len()
    );
}

#[test]
fn an_svg_says_the_same() {
    let picture = drawn((40, 30), Color::TRANSPARENT, |canvas| {
        let faint = Color::from_argb(128, 200, 40, 40);
        canvas.draw_rect(Rect::from_xywh(10.0, 5.0, 20.0, 20.0), &paint(faint));
    });
    let svg = whole(&picture).svg();
    let start = "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"40\" height=\"30\" \
                 viewBox=\"0 0 40 30\"><path fill=\"#c7";
    assert!(svg.starts_with(start), "{svg}");
    assert!(svg.contains("fill-opacity=\"0.50\""), "{svg}");
}

#[test]
fn paths_can_be_moved_and_scaled() {
    let picture = drawn((60, 60), PAPER, |canvas| {
        canvas.draw_rect(Rect::from_xywh(20.0, 10.0, 30.0, 40.0), &paint(INK));
    });
    let traced = whole(&picture);
    let bounds = *path(&traced.shapes[1].path(2.0, (20.0, 10.0))).bounds();
    assert_eq!(bounds, Rect::from_wh(60.0, 80.0));
}

/// What one sees of a colour on black, white or something between.
fn over([r, g, b, a]: [u8; 4], ground: u8) -> [u8; 4] {
    let part = |own: u8| {
        let sum = u32::from(own) * u32::from(a) + u32::from(ground) * u32::from(255 - a);
        u8::try_from(sum / 255).unwrap()
    };
    [part(r), part(g), part(b), 255]
}

/// A colour that isn't like the paper.
#[test]
fn a_sheet_comes_apart_in_its_cells() {
    // A ring in the first cell, a square in the second and nothing in the
    // third, with lines between them.
    let sheet = drawn((300, 100), Color::WHITE, |canvas| {
        let red = paint(Color::from_rgb(200, 40, 40));
        canvas.draw_circle((50.0, 50.0), 30.0, &red);
        canvas.draw_circle((50.0, 50.0), 15.0, &paint(Color::WHITE));
        canvas.draw_rect(Rect::from_xywh(120.0, 20.0, 40.0, 60.0), &red);
        let blue = paint(Color::from_rgb(40, 40, 200));
        canvas.draw_rect(Rect::from_xywh(130.0, 30.0, 10.0, 10.0), &blue);
        canvas.draw_rect(Rect::from_xywh(0.0, 97.0, 300.0, 2.0), &blue);
    });
    let care = Care {
        colors: None,
        without_ground: true,
    };
    let cells = trace(&sheet, care).cells(3, 1);
    let [Some(ring), Some(square), None] = &cells[..] else {
        panic!("{cells:?}");
    };
    assert_eq!((ring.width, ring.height), (60, 60));
    assert_eq!(ring.shapes.len(), 1);
    assert_eq!(ring.shapes[0].outlines.len(), 2);
    assert_eq!((square.width, square.height), (40, 60));
    assert_eq!(square.shapes.len(), 2);
    assert_eq!(
        square.shapes[0].path(1.0, (0.0, 0.0)),
        "M0 0L0 60L40 60L40 0L0 0Z"
    );
    assert_eq!(
        Traced {
            shapes: Vec::new(),
            ..ring.clone()
        }
        .trimmed(),
        None
    );
}

#[test]
fn colors_come_from_those_that_were_asked_for() {
    let picture = drawn((60, 40), Color::WHITE, |canvas| {
        canvas.draw_rect(
            Rect::from_wh(30.0, 40.0),
            &paint(Color::from_rgb(196, 90, 50)),
        );
    });
    let care = Care::default();
    let asked = [[200, 86, 47, 255], [23, 35, 31, 255]];
    let traced = trace(&picture, care).dyed(&asked);
    let colors: Vec<_> = traced.shapes.iter().map(|shape| shape.color).collect();
    // White is nothing like either, so it stays.
    assert_eq!(colors, [[255; 4], [200, 86, 47, 255]]);
    assert_eq!(trace(&picture, care).dyed(&[]), trace(&picture, care));
}

fn color() -> impl Strategy<Value = Color> {
    let all = [INK, LEAF, SKY, Color::RED, Color::from_rgb(240, 160, 20)];
    prop::sample::select(all.to_vec())
}

proptest! {
    #![proptest_config(config(60))]

    #[test]
    fn circles_come_back_as_circles(
        x in 70.0f32..90.0, y in 70.0f32..90.0, radius in 4.0f32..64.0, color in color(),
    ) {
        let picture = exact((160, 160), [PAPER, color], |ax, ay| (ax - x).hypot(ay - y) - radius);
        let traced = whole(&picture);
        prop_assert_eq!(traced.shapes.len(), 2);
        let shape = &traced.shapes[1];
        prop_assert_eq!((shape.points(), curves(shape)), (4, 4));
        let bounds = *path(&shape.path(1.0, (0.0, 0.0))).bounds();
        for (is, want) in [
            (bounds.center_x(), x),
            (bounds.center_y(), y),
            (bounds.width() / 2.0, radius),
            (bounds.height() / 2.0, radius),
        ] {
            prop_assert!((is - want).abs() < 0.05, "{:?} for {} {} {}", bounds, x, y, radius);
        }
    }

    #[test]
    fn corners_stay_corners(
        count in 3u8..7, radius in 36.0f32..70.0, turn in 0.0f32..TAU, color in color(),
    ) {
        let tips: Vec<(f32, f32)> = (0..count)
            .map(|tip| {
                let angle = turn + TAU * f32::from(tip) / f32::from(count);
                (80.0 + radius * angle.cos(), 80.0 + radius * angle.sin())
            })
            .collect();
        let picture = drawn((160, 160), PAPER, |canvas| {
            let mut shape = PathBuilder::new();
            shape.move_to(tips[0]);
            for tip in &tips[1..] {
                shape.line_to(*tip);
            }
            shape.close();
            canvas.draw_path(&shape.detach(), &paint(color));
        });
        let traced = whole(&picture);
        let shape = traced.shapes.last().unwrap();
        prop_assert_eq!(shape.points(), usize::from(count), "{}", shape.path(1.0, (0.0, 0.0)));
        let stops = stops(shape);
        for (x, y) in tips {
            let tip = Point::new(f64::from(x), f64::from(y));
            let off = stops.iter().map(|stop| stop.away(tip)).fold(f64::INFINITY, f64::min);
            prop_assert!(off < 0.35, "{off} off");
        }
    }

    #[test]
    fn any_drawing_looks_the_same_again(
        things in prop::collection::vec(
            (0u8..3, 0.0f32..150.0, 0.0f32..150.0, 12.0f32..70.0, 12.0f32..70.0, 0.0f32..90.0, color()),
            1..9,
        ),
    ) {
        let picture = drawn((160, 160), PAPER, |canvas| {
            for (kind, x, y, w, h, turn, color) in things {
                let rect = Rect::from_xywh(x, y, w, h);
                canvas.save();
                canvas.rotate(turn, Some(rect.center()));
                match kind {
                    0 => canvas.draw_rect(rect, &paint(color)),
                    1 => canvas.draw_oval(rect, &paint(color)),
                    _ => canvas.draw_rrect(RRect::new_rect_xy(rect, 6.0, 6.0), &paint(color)),
                };
                canvas.restore();
            }
        });
        for without_ground in [false, true] {
            let care = Care { without_ground, ..Care::default() };
            let traced = trace(&picture, care);
            let behind = if without_ground { PAPER } else { Color::MAGENTA };
            let again = redrawn(&traced, behind);
            let far = (0..160 * 160).filter(|place| {
                let (x, y) = (place % 160, place / 160);
                apart(again.at(x, y), picture.at(x, y)) > 60
            });
            // Only some of the pixels along edges, which are 1 in 20 here.
            let far = far.count();
            prop_assert!(far < 160 * 160 / 200, "{far} pixels look different");
        }
    }

    #[test]
    fn what_one_can_see_through_looks_the_same_again(
        things in prop::collection::vec(
            (any::<bool>(), 0.0f32..110.0, 0.0f32..110.0, 16.0f32..60.0, color(), 0usize..4),
            1..6,
        ),
    ) {
        let picture = drawn((160, 160), Color::TRANSPARENT, |canvas| {
            for (is_round, x, y, side, color, faint) in things {
                let alpha = [255, 255, 150, 70][faint];
                let mut paint = paint(color.with_a(alpha));
                // As if somebody had cut it out and put it there.
                paint.set_blend_mode(skia_safe::BlendMode::Src).set_anti_alias(false);
                let rect = Rect::from_xywh(x.round(), y.round(), side.round(), side.round());
                if is_round {
                    canvas.draw_oval(rect, &paint);
                } else {
                    canvas.draw_rect(rect, &paint);
                }
            }
        });
        let again = redrawn(&whole(&picture), Color::TRANSPARENT);
        let far = (0..160 * 160).filter(|place| {
            let (x, y) = (place % 160, place / 160);
            [0, 255].iter().any(|ground| {
                apart(over(again.at(x, y), *ground), over(picture.at(x, y), *ground)) > 60
            })
        });
        let far = far.count();
        prop_assert!(far < 160 * 160 / 60, "{far} pixels look different");
    }

    #[test]
    fn no_picture_is_too_odd(
        width in 1usize..24, height in 1usize..24, seed in any::<u64>(), kinds in 1u8..6,
        colors in prop::option::of(1usize..6), without_ground in any::<bool>(),
    ) {
        let mut dice = fastrand::Rng::with_seed(seed);
        let mut picture = Pixels::clear(width, height);
        for pixel in picture.data.as_chunks_mut::<4>().0 {
            let kind = dice.u8(0..kinds);
            *pixel = [kind * 50, 255 - kind * 40, kind * 30, if kind == 4 { 0 } else { 255 }];
        }
        let traced = trace(&picture, Care { colors, without_ground });
        for shape in &traced.shapes {
            let data = shape.path(1.0, (0.0, 0.0));
            prop_assert!(!data.contains("NaN") && !data.contains("inf"), "{data}");
        }
    }

    #[test]
    fn a_trimmed_drawing_is_the_same_somewhere_else(
        circles in prop::collection::vec((20.0f32..180.0, 20.0f32..100.0, 4.0f32..18.0), 1..4),
    ) {
        let picture = drawn((200, 120), Color::WHITE, |canvas| {
            for (x, y, r) in &circles {
                canvas.draw_circle((*x, *y), *r, &paint(Color::from_rgb(20, 120, 90)));
            }
        });
        let care = Care { colors: None, without_ground: true };
        let whole = trace(&picture, care);
        let own = whole.trimmed().unwrap();
        let near = |one: f64, other: f64| (one - other).abs() < 0.6;
        let edge = |pick: fn(&(f32, f32, f32)) -> f32| {
            circles.iter().map(pick).fold(f32::INFINITY, f32::min)
        };
        let (left, top) = (edge(|(x, _, r)| x - r), edge(|(_, y, r)| y - r));
        let (right, bottom) = (-edge(|(x, _, r)| -x - r), -edge(|(_, y, r)| -y - r));
        #[expect(clippy::cast_precision_loss, reason = "a small picture")]
        let size = (own.width as f64, own.height as f64);
        prop_assert!((size.0 - f64::from(right - left)).abs() < 1.6);
        prop_assert!((size.1 - f64::from(bottom - top)).abs() < 1.6);
        let (first, moved) = (stops(&whole.shapes[0]), stops(&own.shapes[0]));
        prop_assert_eq!(first.len(), moved.len());
        for (a, b) in first.iter().zip(&moved) {
            prop_assert!(near(a.x - b.x, f64::from(left)), "{} {} {}", a.x, b.x, left);
            prop_assert!(near(a.y - b.y, f64::from(top)));
        }
        // One cell has everything.
        let cells = whole.cells(1, 1);
        prop_assert_eq!(cells[0].as_ref(), Some(&own));
    }
}
