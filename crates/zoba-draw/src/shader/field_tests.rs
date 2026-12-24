//
//  Zoba
//  field_tests.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for distances to edges.

#![allow(
    clippy::unwrap_used,
    clippy::needless_pass_by_value,
    reason = "tests may be blunt"
)]

use proptest::prelude::*;
use skia_safe::{Paint, PathBuilder};

use super::*;
use crate::shape::rounded;

const SIDE: usize = 100;

/// The distances over a square of 100 by 100, read back as numbers.
fn read(shader: &Shader) -> impl Fn(usize, usize) -> [f32; 4] + use<> {
    let info = ImageInfo::new((100, 100), ColorType::RGBAF32, AlphaType::Unpremul, None);
    let mut surface = surfaces::raster(&info, None, None).unwrap();
    let mut paint = Paint::default();
    paint.set_shader(shader.clone());
    paint.set_blend_mode(skia_safe::BlendMode::Src);
    surface.canvas().draw_paint(&paint);
    let mut bytes = vec![0; SIDE * SIDE * 16];
    let image = surface.image_snapshot();
    assert!(image.read_pixels(&info, &mut bytes, SIDE * 16, (0, 0), CachingHint::Allow));
    move |x, y| {
        let at = (y * SIDE + x) * 16;
        std::array::from_fn(|part| {
            let at = at + part * 4;
            f32::from_ne_bytes(bytes[at..at + 4].try_into().unwrap())
        })
    }
}

fn near(got: f32, wanted: f32) -> bool {
    (got - wanted).abs() < 0.3
}

fn area() -> SkRect {
    SkRect::from_wh(100.0, 100.0)
}

fn circle() -> Path {
    let mut path = PathBuilder::new();
    path.add_circle((50.0, 50.0), 30.0, None);
    path.detach()
}

#[test]
fn a_box_is_measured_exactly() {
    let shape = Outline::Box(rounded(100.0, 100.0, [20.0, 0.0, 0.0, 50.0]));
    let at = read(&Fields::default().around(&shape, area()).unwrap());
    assert!(near(at(50, 10)[0], 10.5) && near(at(89, 50)[0], 10.5));
    assert!(near(at(99, 0)[0], 0.5), "a sharp corner");
    assert!(
        near(at(0, 0)[0], 20.0 - 19.5 * 2.0_f32.sqrt()),
        "a round one"
    );
    assert!(
        near(at(0, 99)[0], 50.0 - 49.5 * 2.0_f32.sqrt()),
        "a rounder one"
    );
    let [_, right, up, _] = at(50, 2);
    assert!(near(right, 0.0) && near(up, -1.0), "in is down at the top");
    let [_, right, up, _] = at(2, 50);
    assert!(near(right, 1.0) && near(up, 0.0));
}

#[test]
fn any_other_shape_is_measured_too() {
    let at = read(&Fields::default().around(&circle().into(), area()).unwrap());
    assert!(near(at(50, 50)[0], 29.3) && near(at(30, 50)[0], 10.5));
    assert!(near(at(5, 50)[0], -14.5), "outside is less than nothing");
    let [_, right, up, _] = at(28, 28);
    assert!(near(right, 0.707) && near(up, -0.707), "{right} {up}");
    let [_, right, up, _] = at(28, 72);
    assert!(near(right, 0.707) && near(up, 0.707));
}

#[test]
fn directions_turn_smoothly_along_a_curve() {
    let at = read(&Fields::default().around(&circle().into(), area()).unwrap());
    let (mut sum, mut worst, mut count) = (0.0, 0.0_f32, 0.0);
    for y in 0..SIDE {
        for x in 0..SIDE {
            let to_middle = |n: usize| 49.5 - f32::from(u8::try_from(n).unwrap());
            let (right, down) = (to_middle(x), to_middle(y));
            let far = right.hypot(down);
            if (8.0..45.0).contains(&far) {
                let [_, x, y, _] = at(x, y);
                let off = (x - right / far).hypot(y + down / far);
                (sum, worst, count) = (sum + off, worst.max(off), count + 1.0);
            }
        }
    }
    let usual = sum / count;
    assert!(usual < 0.017 && worst < 0.06, "{usual}, at most {worst}");
}

#[test]
fn where_two_slopes_meet_they_turn_over_a_few_pixels() {
    let square = Outline::Box(rounded(100.0, 100.0, [0.0; 4]));
    let drawn = Outline::from(square.path());
    for shape in [square, drawn] {
        let at = read(&Fields::default().around(&shape, area()).unwrap());
        for y in 5..20 {
            let steps: Vec<_> = (y - 4..=y + 4).map(|x| at(x, y)[1]).collect();
            assert!(near(steps[0], 1.0) && near(steps[8], 0.0), "{steps:?}");
            let most = steps.windows(2).map(|two| (two[1] - two[0]).abs());
            assert!(most.fold(0.0, f32::max) < 0.67, "{steps:?}");
        }
    }
}

#[test]
fn an_uneven_corner_is_measured_as_a_shape() {
    let oval = Outline::Box(RRect::new_oval(SkRect::from_wh(100.0, 40.0)));
    let at = read(&Fields::default().around(&oval, area()).unwrap());
    assert!(near(at(50, 0)[0], 0.5) && at(2, 2)[0] < 0.0);
}

#[test]
fn distances_are_measured_once() {
    let mut fields = Fields::default();
    for _ in 0..3 {
        fields.around(&circle().into(), area()).unwrap();
    }
    assert_eq!(fields.drawn.len(), 1);
    for size in 1..=u8::try_from(KEPT).unwrap() {
        let area = SkRect::from_wh(f32::from(size), 10.0);
        fields.around(&circle().into(), area).unwrap();
    }
    assert!(fields.drawn.len() < KEPT);
}

#[test]
fn a_shape_as_large_as_the_area_has_its_edge_there() {
    let whole = Path::rect(area(), None).into();
    let at = read(&Fields::default().around(&whole, area()).unwrap());
    assert!(near(at(0, 50)[0], 0.5) && near(at(99, 50)[0], 0.5));
    assert!(near(at(50, 20)[0], 20.5) && near(at(50, 50)[0], 49.5));
}

#[test]
fn nothing_and_everything_have_no_edge() {
    let nothing = read(&measured(&area(), |_| {}).unwrap());
    assert!(nothing(50, 50)[0] < -100.0);
    let all = read(
        &measured(&area(), |canvas| {
            canvas.draw_paint(&Paint::default());
        })
        .unwrap(),
    );
    assert!(all(50, 50)[0] > 100.0);
    assert!(measured(&SkRect::default(), |_| {}).is_none());
}

proptest! {
    #![proptest_config(zoba_file::testing::config(24))]

    /// A turned box, wherever it is, is as far away as geometry says.
    #[test]
    fn distances_are_right_for_turned_shapes(
        turn in 0.0_f32..90.0, w in 20.0_f32..50.0, h in 20.0_f32..50.0,
        x in 5_usize..95, y in 5_usize..95,
    ) {
        let rect = SkRect::from_xywh(50.0 - w / 2.0, 50.0 - h / 2.0, w, h);
        let matrix = Matrix::rotate_deg_pivot(turn, (50.0, 50.0));
        let path = Path::rect(rect, None).with_transform(&matrix);
        let at = read(&Fields::default().around(&path.into(), area()).unwrap());
        #[expect(clippy::cast_precision_loss, reason = "at most 100")]
        let place = skia_safe::Point::new(x as f32 + 0.5, y as f32 + 0.5);
        let flat = matrix.invert().unwrap().map_point(place) - skia_safe::Point::new(50.0, 50.0);
        let (out_x, out_y) = (flat.x.abs() - w / 2.0, flat.y.abs() - h / 2.0);
        let wanted = -(out_x.max(out_y).min(0.0) + out_x.max(0.0).hypot(out_y.max(0.0)));
        let got = at(x, y)[0];
        prop_assert!((got - wanted).abs() < 0.35, "{got} instead of {wanted}");
    }
}
