//
//  Zoba
//  shadow_tests.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for shadows.

#![allow(
    clippy::unwrap_used,
    clippy::needless_pass_by_value,
    reason = "tests may be blunt"
)]

use serde_json::{Value as Json, json};

use crate::testing::{Photo, photo};

/// A 40 by 40 layer in the middle with a shadow.
fn shaded(mut layer: Json, shadow: Json) -> Photo {
    let mut effect = shadow;
    effect["effect"] = json!("shadow");
    layer["effects"] = json!([effect]);
    for (key, value) in [("x", 30), ("y", 30), ("w", 40), ("h", 40)] {
        layer[key] = json!(value);
    }
    photo(&[layer])
}

fn hard(x: f64, y: f64, spread: f64) -> Json {
    json!({"x": x, "y": y, "blur": 0, "spread": spread, "color": "#000000"})
}

#[test]
fn a_shadow_falls_where_it_is_sent() {
    let photo = shaded(
        json!({"type": "rect", "fill": "#FF0000"}),
        hard(10.0, 20.0, 0.0),
    );
    assert!(photo.is((50, 50), "#FF0000") && photo.dark(75, 85) == 255);
    assert!(photo.dark(35, 75) == 0 && photo.dark(75, 35) == 0);
}

#[test]
fn a_shadow_can_be_bigger_or_smaller() {
    let sized = |spread| {
        shaded(
            json!({"type": "rect", "fill": "#FF0000"}),
            hard(0.0, 30.0, spread),
        )
    };
    let height = |photo: &Photo| (70..100).filter(|y| photo.dark(50, *y) > 128).count();
    let width = |photo: &Photo| (0..100).filter(|x| photo.dark(*x, 90) > 128).count();
    assert_eq!((width(&sized(0.0)), width(&sized(5.0))), (40, 50));
    assert_eq!(width(&sized(-5.0)), 30);
    assert_eq!(height(&sized(-5.0)), 25);
}

#[test]
fn a_soft_shadow_fades_over_twice_its_blur() {
    let soft = json!({"x": 0, "y": 0, "blur": 20, "color": "#000000"});
    let photo = shaded(json!({"type": "rect", "fill": "#FF0000"}), soft);
    let line = [29, 25, 20, 15, 10].map(|x| photo.dark(x, 50));
    assert!((100..=135).contains(&line[0]), "{line:?}");
    assert!(line.windows(2).all(|pair| pair[0] > pair[1]), "{line:?}");
    assert!(photo.dark(2, 50) < 3);
}

#[test]
fn a_shadow_does_not_show_through_glass() {
    let clear = json!({"type": "rect", "fill": "#FF000020"});
    let photo = shaded(clear, hard(0.0, 0.0, 6.0));
    assert!(photo.dark(50, 50) < 5, "no black behind the pink");
    assert_eq!(photo.dark(26, 50), 255);
}

#[test]
fn a_ring_casts_the_shadow_of_a_ring() {
    let ring = json!({"type": "rect", "stroke": {"paint": "#FF0000", "width": 2}});
    let photo = shaded(ring, hard(15.0, 0.0, 0.0));
    assert!(photo.dark(45, 50) == 255 && photo.dark(84, 50) == 255);
    assert!(photo.dark(60, 50) == 0, "nothing in the middle");
}

#[test]
fn a_border_outside_a_shape_casts_a_shadow_as_well() {
    let edges = |kind: &str, align: &str| {
        let mut layer = json!({"type": kind, "fill": "#FF0000",
            "stroke": {"paint": "#FF0000", "width": 6, "align": align}});
        if kind == "path" {
            layer["d"] = json!("M0 0 H10 V10 H0 Z");
        }
        let photo = shaded(layer, hard(0.0, 25.0, 0.0));
        (0..100).filter(|x| photo.dark(*x, 85) > 128).count()
    };
    for kind in ["rect", "path"] {
        assert_eq!(edges(kind, "inside"), 40, "{kind}");
        assert_eq!(edges(kind, "center"), 46, "{kind}");
        assert_eq!(edges(kind, "outside"), 52, "{kind}");
    }
}

#[test]
fn a_frame_with_nothing_of_its_own_casts_the_shadow_of_what_is_in_it() {
    let frame = json!({"type": "frame", "children": [
        {"type": "ellipse", "w": 20, "h": 20, "fill": "#FF0000"},
    ]});
    let photo = shaded(frame, hard(0.0, 25.0, 0.0));
    assert_eq!(photo.dark(40, 65), 255);
    assert!(photo.dark(31, 56) == 0, "round, like the ellipse");
    assert!(photo.dark(60, 65) == 0);
}

#[test]
fn text_and_lines_cast_shadows_too() {
    let words =
        json!({"type": "text", "text": "\u{2588}", "font": "Menlo", "size": 40, "fill": "#FF0000"});
    let photo = shaded(words, hard(30.0, 0.0, 0.0));
    assert!(photo.dark(70, 50) == 255);
    let line =
        json!({"type": "path", "d": "M0 0 L10 10", "stroke": {"paint": "#FF0000", "width": 4}});
    let photo = shaded(line, hard(20.0, 0.0, 0.0));
    assert!(photo.dark(70, 50) > 200 && photo.dark(50, 65) == 0);
}

#[test]
fn a_shadow_of_an_odd_shape_can_grow_and_shrink() {
    let round = |spread| {
        let slice = json!({"type": "ellipse", "arc": [0, 180], "fill": "#FF0000"});
        let photo = shaded(slice, hard(0.0, 25.0, spread));
        (0..100).filter(|x| photo.dark(*x, 80) > 128).count()
    };
    assert!(round(4.0) > round(0.0) + 4 && round(-4.0) + 4 < round(0.0));
    let loose = |spread| {
        let frame = json!({"type": "frame", "children": [
            {"type": "rect", "w": 40, "h": 20, "fill": "#FF0000"},
        ]});
        let photo = shaded(frame, hard(0.0, 40.0, spread));
        (0..100).filter(|x| photo.dark(*x, 80) > 128).count()
    };
    assert_eq!((loose(0.0), loose(5.0), loose(-5.0)), (40, 50, 30));
}

#[test]
fn an_inner_shadow_stays_inside() {
    let shadow = json!({"x": 6, "y": 0, "blur": 0, "inner": true, "color": "#000000"});
    let photo = shaded(json!({"type": "rect", "fill": "#FF0000"}), shadow);
    assert!(photo.dark(33, 50) == 255 && photo.is((40, 50), "#FF0000"));
    assert!(photo.is((68, 50), "#FF0000") && photo.dark(72, 50) == 0);
    let soft = json!({"x": 0, "y": 0, "blur": 12, "spread": 2, "inner": true, "color": "#000000"});
    let photo = shaded(json!({"type": "ellipse", "fill": "#FFFFFF"}), soft);
    assert!(photo.dark(31, 50) > 120 && photo.dark(50, 50) < 5);
    assert_eq!(photo.dark(20, 50), 0);
}

#[test]
fn letters_can_have_a_shadow_inside() {
    let words =
        json!({"type": "text", "text": "\u{2588}", "font": "Menlo", "size": 40, "fill": "#FF0000"});
    let shadow = json!({"x": 6, "y": 0, "blur": 0, "inner": true, "color": "#000000"});
    let photo = shaded(words, shadow);
    assert!(photo.dark(33, 50) == 255 && photo.is((45, 50), "#FF0000"));
}

#[test]
fn a_shadow_nobody_can_see_is_left_out() {
    let shadow = json!({"x": 20, "y": 0, "blur": 4, "color": "#00000000"});
    let photo = shaded(json!({"type": "rect", "fill": "#FF0000"}), shadow);
    assert!(photo.dark(80, 50) == 0);
}

#[test]
fn a_picture_with_holes_casts_a_shadow_with_holes() {
    let ring = json!({"type": "frame", "opacity": 0.5, "fill": "#000000"});
    let photo = shaded(ring, hard(20.0, 0.0, 0.0));
    assert!(
        (120..=135).contains(&photo.dark(80, 50)),
        "the shadow fades with its layer"
    );
}
