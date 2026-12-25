//
//  Zoba
//  cut_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use proptest::prelude::*;
use skia_safe::{Color, PaintStyle};
use zoba_file::testing::config;

use super::*;
use crate::testing::{apart, drawn, exact, paint};

/// A ring in one colour on white, like a letter O.
fn ring(more: Option<Color>) -> Pixels {
    drawn((80, 80), Color::WHITE, |canvas| {
        let mut line = paint(Color::from_rgb(20, 40, 160));
        line.set_style(PaintStyle::Stroke).set_stroke_width(12.0);
        canvas.draw_circle((40.0, 40.0), 24.0, &line);
        if let Some(color) = more {
            canvas.draw_circle((66.0, 66.0), 9.0, &paint(color));
        }
    })
}

#[test]
fn a_letter_loses_what_is_inside_it_too() {
    let cut = cut_out(&ring(None), None).unwrap();
    let solid = |x, y| cut.at(x, y)[3];
    assert_eq!((solid(2, 2), solid(40, 40), solid(16, 40)), (0, 0, 255));
    let kept = cut_out(&ring(None), Some(false)).unwrap();
    assert_eq!(kept.at(40, 40), [255, 255, 255, 255]);
}

#[test]
fn a_drawing_keeps_what_is_inside_it() {
    // The white of an eye isn't its ground.
    let picture = ring(Some(Color::RED));
    let cut = cut_out(&picture, None).unwrap();
    assert_eq!(cut.at(40, 40), [255, 255, 255, 255]);
    assert_eq!(cut.at(2, 2)[3], 0);
    let holes = cut_out(&picture, Some(true)).unwrap();
    assert_eq!(holes.at(40, 40)[3], 0);
    assert_eq!(holes.at(66, 66), [255, 0, 0, 255]);
}

#[test]
fn a_plain_sheet_has_nothing_in_it() {
    let sheet = drawn((60, 40), Color::from_rgb(200, 190, 180), |_| {});
    assert_eq!(cut_out(&sheet, None), Err(CantCut::Nothing));
}

#[test]
#[cfg(target_os = "macos")]
fn the_mac_finds_what_a_photo_shows() {
    // A ball in the light, on a floor that isn't quite plain.
    let side = 256usize;
    let mut picture = Pixels::clear(side, side);
    let mut dice = fastrand::Rng::with_seed(24);
    for (place, pixel) in picture.data.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        #[expect(clippy::cast_precision_loss, reason = "a small picture")]
        let (x, y) = ((place % side) as f32, (place / side) as f32);
        let (dx, dy) = ((x - 128.0) / 70.0, (y - 128.0) / 70.0);
        let far = dx * dx + dy * dy;
        let light = if far < 1.0 {
            let high = (1.0 - far).sqrt();
            let lit = (0.5 * high - 0.5 * dx - 0.6 * dy).clamp(0.05, 1.0);
            [230.0 * lit + 20.0, 70.0 * lit + 10.0, 40.0 * lit + 10.0]
        } else {
            [170.0 - y * 0.2, 180.0 - y * 0.2, 190.0 - y * 0.15]
        };
        let noise = dice.f32() * 6.0;
        *pixel = [
            byte(light[0] + noise),
            byte(light[1] + noise),
            byte(light[2] + noise),
            255,
        ];
    }
    let cut = cut_out(&picture, None).unwrap();
    assert_eq!((cut.width, cut.height), (side, side));
    assert!(cut.at(128, 128)[3] > 240, "{:?}", cut.at(128, 128));
    assert_eq!((cut.at(4, 4)[3], cut.at(250, 250)[3]), (0, 0));
    let solid = cut.data.as_chunks::<4>().0.iter();
    let solid = solid.filter(|pixel| pixel[3] > 128).count();
    // The ball has 15,394 pixels.
    assert!((13_000..18_000).contains(&solid), "{solid}");
}

#[test]
fn a_rim_takes_the_colours_next_to_it() {
    let picture = drawn((12, 1), Color::GREEN, |canvas| {
        canvas.draw_rect(skia_safe::Rect::from_wh(6.0, 1.0), &paint(Color::RED));
    });
    let mask = [1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 0.5, 0.25, 0.0, 0.0, 0.01, 0.0];
    let cut = masked(&picture, &mask);
    assert_eq!(cut.at(5, 0), [255, 0, 0, 255]);
    assert_eq!(cut.at(6, 0), [128, 128, 0, 128]);
    assert_eq!(cut.at(7, 0), [191, 64, 0, 64]);
    assert_eq!((cut.at(8, 0)[3], cut.at(10, 0)[3]), (0, 0));
}

#[test]
fn reasons_are_told() {
    let said = [
        CantCut::Nothing,
        CantCut::TooOld,
        CantCut::Failed("no".to_owned()),
    ]
    .map(|why| why.to_string());
    assert!(said[0].contains("stands out") && said[1].contains("macOS 14"));
    assert!(said[2].ends_with(": no"));
}

proptest! {
    #![proptest_config(config(24))]

    #[test]
    fn a_drawing_can_be_put_on_another_ground(
        x in 34.0f32..46.0, y in 34.0f32..46.0, radius in 6.0f32..28.0,
        ink in prop::sample::select(vec![Color::RED, Color::BLACK, Color::from_rgb(30, 130, 90)]),
        ground in prop::sample::select(vec![Color::WHITE, Color::from_rgb(250, 240, 220)]),
    ) {
        let on = |ground| exact((80, 80), [ground, ink], |ax, ay| (ax - x).hypot(ay - y) - radius);
        let cut = cut_out(&on(ground), None).unwrap();
        // The same as if it had been drawn there in the first place.
        let there = on(Color::BLUE);
        for row in 0..80 {
            for column in 0..80 {
                let [r, g, b, a] = cut.at(column, row);
                let part = f32::from(a) / 255.0;
                let blend = |over: u8, under: f32| byte(f32::from(over) * part + under * (1.0 - part));
                let put = [blend(r, 0.0), blend(g, 0.0), blend(b, 255.0), 255];
                let was = there.at(column, row);
                prop_assert!(apart(put, was) < 14, "{put:?} is {was:?} at {column}, {row}");
            }
        }
    }
}
