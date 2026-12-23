//
//  Zoba
//  mesh_tests.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for mesh gradients.

#![allow(
    clippy::unwrap_used,
    clippy::needless_pass_by_value,
    reason = "tests may be blunt"
)]

use proptest::prelude::*;
use serde_json::{Value as Json, json};

use super::*;
use crate::testing::{Photo, develop, photo};

fn meshed(more: &Json) -> Photo {
    let mut fill = json!({"paint": "mesh"});
    for (key, value) in more.as_object().unwrap() {
        fill[key] = value.clone();
    }
    photo(&[json!({"type": "rect", "w": 100, "h": 100, "fill": fill})])
}

fn ink(color: &str) -> Ink {
    color.parse().unwrap()
}

#[test]
fn every_corner_has_its_colour() {
    let photo = meshed(&json!({"columns": 2, "rows": 2,
        "colors": ["#FF0000", "#00FF00", "#0000FF", "#FFFFFF"]}));
    let near = |x: usize, y: usize, wanted: [u8; 3]| {
        let at = photo.at(x, y);
        assert!(
            wanted
                .iter()
                .zip(at)
                .all(|(want, got)| want.abs_diff(got) < 12),
            "{x} {y}: {at:?}"
        );
    };
    near(1, 1, [255, 0, 0]);
    near(98, 1, [0, 255, 0]);
    near(1, 98, [0, 0, 255]);
    near(98, 98, [255, 255, 255]);
    near(50, 50, [128, 128, 128]);
}

#[test]
fn the_middle_point_pulls_its_colour_along() {
    let colors = [
        "#FFFFFF", "#FFFFFF", "#FFFFFF", "#FFFFFF", "#000000", "#FFFFFF", "#FFFFFF", "#FFFFFF",
        "#FFFFFF",
    ];
    let points = |x: f64| {
        json!([
            [0, 0],
            [0.5, 0],
            [1, 0],
            [0, 0.5],
            [x, 0.5],
            [1, 0.5],
            [0, 1],
            [0.5, 1],
            [1, 1]
        ])
    };
    let mesh =
        |x: f64| meshed(&json!({"columns": 3, "rows": 3, "colors": colors, "points": points(x)}));
    let darkest = |photo: &Photo| (0..100).max_by_key(|x| photo.dark(*x, 50)).unwrap();
    assert!((48..=52).contains(&darkest(&mesh(0.5))));
    assert!((67..=73).contains(&darkest(&mesh(0.7))));
}

#[test]
fn a_picture_of_a_mesh_is_made_once() {
    let mut meshes = Meshes::default();
    let colors = [ink("#F00"), ink("#0F0"), ink("#00F"), ink("#FFF")];
    let mut image = |w: f32, h: f32| {
        let area = SkRect::from_wh(w, h);
        meshes.image(2, 2, &colors, &[], area)
    };
    let first = image(100.0, 100.0).unwrap();
    assert_eq!(
        first.unique_id(),
        image(1000.0, 1000.0).unwrap().unique_id()
    );
    assert_ne!(first.unique_id(), image(100.0, 50.0).unwrap().unique_id());
    assert!(image(0.0, 50.0).is_none());
    let mut kept = Meshes::default();
    for step in 0..=u8::try_from(KEPT).unwrap() {
        let colors = [Ink {
            r: step,
            ..ink("#000")
        }; 4];
        kept.image(2, 2, &colors, &[], SkRect::from_wh(10.0, 10.0));
    }
    assert_eq!(
        kept.drawn.len(),
        1,
        "it starts again when there are too many"
    );
}

#[test]
fn a_mesh_without_enough_colours_is_nothing() {
    let area = SkRect::from_wh(10.0, 10.0);
    let mut meshes = Meshes::default();
    assert!(meshes.image(3, 3, &[ink("#F00"); 4], &[], area).is_none());
    assert!(meshes.image(1, 4, &[ink("#F00"); 4], &[], area).is_none());
}

#[test]
fn bends_curve_the_lines_between_points() {
    let straight = json!([[0, 0], [1, 0], [0, 1], [1, 1]]);
    let bent = json!([
        {"at": [0, 0], "bottom": [0.6, 0.3]}, [1, 0],
        {"at": [0, 1], "top": [0.6, -0.3]}, [1, 1],
    ]);
    let left = |points: Json| {
        let photo = meshed(&json!({"columns": 2, "rows": 2, "points": points,
            "colors": ["#000000", "#000000", "#000000", "#000000"]}));
        (0..100).find(|x| photo.dark(*x, 50) > 128).unwrap()
    };
    assert_eq!(left(straight), 0);
    assert!((40..50).contains(&left(bent)));
}

#[test]
fn a_mesh_can_fade_to_nothing() {
    let photo = meshed(&json!({"columns": 2, "rows": 2,
        "colors": ["#000000", "#00000000", "#000000", "#00000000"]}));
    assert!(photo.dark(2, 50) > 240 && photo.dark(97, 50) < 15);
    assert!((110..150).contains(&photo.dark(50, 50)));
}

proptest! {
    #![proptest_config(zoba_file::testing::config(24))]

    /// However the points lie, a mesh of one colour is that colour, with no
    /// lines where its patches meet.
    #[test]
    fn patches_meet_without_lines(
        shift in prop::collection::vec((-0.12_f64..0.12, -0.12_f64..0.12), 16),
        r in 0_u8..=255, g in 0_u8..=255,
    ) {
        let ink = Ink { r, g, ..self::ink("#00000080") };
        let real = |value: f64| zoba_file::Real::new(value).unwrap();
        let points: Vec<_> = (0..16_u8)
            .zip(shift)
            .map(|(at, (x, y))| {
                let (column, row) = (at % 4, at / 4);
                let edge = |at: u8, by: f64| if at.is_multiple_of(3) { 0.0 } else { by };
                MeshPoint {
                    at: [
                        real(f64::from(column) / 3.0 + edge(column, x)),
                        real(f64::from(row) / 3.0 + edge(row, y)),
                    ],
                    handles: [None; 4],
                }
            })
            .collect();
        let image = Meshes::default()
            .image(4, 4, &[ink; 16], &points, SkRect::from_wh(64.0, 64.0))
            .unwrap();
        let photo = develop(&image);
        for x in 1..image.width() - 1 {
            for y in (1..image.height() - 1).step_by(7) {
                let at = photo.at(usize::try_from(x).unwrap(), usize::try_from(y).unwrap());
                prop_assert!(at[0].abs_diff(r) <= 2 && at[1].abs_diff(g) <= 2, "{at:?}");
                prop_assert!(at[3].abs_diff(0x80) <= 1, "no gap and no overlap: {at:?}");
            }
        }
    }
}
