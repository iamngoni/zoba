//
//  Zoba
//  export_tests.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for making pictures.

#![allow(
    clippy::unwrap_used,
    clippy::needless_pass_by_value,
    reason = "tests may be blunt"
)]

use serde_json::json;
use skia_safe::{Data, images};

use super::*;
use crate::{
    Stock,
    testing::{Photo, develop, stage},
};

fn shot(w: f64, h: f64, scale: f32) -> Shot {
    Shot {
        area: Rect::new(0.0, 0.0, w, h),
        scale,
        background: None,
    }
}

/// A red box with a see-through right half, 20 by 10.
fn half() -> Image {
    let nodes = stage(&[
        json!({"type": "frame", "x": 40, "y": 30, "w": 20, "h": 10, "children": [
            {"type": "rect", "w": 10, "h": 10, "fill": "#FF0000"},
        ]}),
    ]);
    let mut artist = Artist::new(&Stock::default());
    artist
        .picture(&[&nodes[0]], &Shot::of(&nodes[0]), &Look::default())
        .unwrap()
}

fn written(format: Format) -> Photo {
    let bytes = encode(&half(), format).unwrap();
    let image = images::deferred_from_encoded_data(Data::new_copy(&bytes), None).unwrap();
    assert_eq!((image.width(), image.height()), (20, 10));
    develop(&image)
}

#[test]
fn a_picture_is_as_large_as_it_was_asked_to_be() {
    assert_eq!(shot(100.0, 50.0, 2.0).size(), Ok((200, 100)));
    assert_eq!(shot(100.2, 50.0, 1.0).size(), Ok((101, 50)));
    assert_eq!(
        shot(33.333_333, 10.0, 3.0).size(),
        Ok((100, 30)),
        "rounding is forgiven"
    );
}

#[test]
fn a_picture_of_nothing_or_too_much_is_refused() {
    let wrong = [(0.0, 10.0), (10.0, 0.0), (-5.0, 5.0), (f64::NAN, 5.0)];
    for (w, h) in wrong {
        assert_eq!(shot(w, h, 1.0).size(), Err(CantExport::Empty));
    }
    let long = shot(20_000.0, 10.0, 1.0).size().unwrap_err();
    assert_eq!(long, CantExport::TooBig(20_000, 10));
    assert!(
        long.to_string()
            .contains("20000\u{d7}10 pixels, and 16384 is the most")
    );
    assert!(shot(16_384.0, 16_384.0, 1.0).size().is_ok());
    assert!(matches!(
        shot(1e30, 1e30, 1.0).size(),
        Err(CantExport::TooBig(..))
    ));
    let mut artist = Artist::new(&Stock::default());
    let none = artist.picture(&[], &shot(0.0, 0.0, 1.0), &Look::default());
    assert_eq!(none.unwrap_err(), CantExport::Empty);
}

#[test]
fn a_png_keeps_what_is_see_through() {
    let photo = written(Format::Png);
    assert_eq!(photo.at(5, 5), [255, 0, 0, 255]);
    assert_eq!(photo.at(15, 5), [0, 0, 0, 0]);
}

#[test]
fn a_jpeg_is_on_white() {
    for quality in [70, 100] {
        let photo = written(Format::Jpeg(quality));
        assert!(photo.at(3, 5)[0] > 245 && photo.at(3, 5)[1] < 15);
        assert!(photo.dark(17, 5) < 8, "{quality}: {:?}", photo.at(17, 5));
    }
}

#[test]
fn a_webp_is_exact_at_its_best() {
    let photo = written(Format::Webp(100));
    assert_eq!(photo.at(5, 5), [255, 0, 0, 255]);
    assert_eq!(photo.at(15, 5)[3], 0);
    assert!(written(Format::Webp(60)).at(3, 5)[0] > 230);
}

#[test]
fn a_picture_can_have_a_background_and_a_scale() {
    let nodes = stage(&[json!({"type": "rect", "w": 10, "h": 10, "fill": "#FF0000"})]);
    let shot = Shot {
        background: Some("#0000FF".parse().unwrap()),
        ..shot(20.0, 10.0, 3.0)
    };
    let mut artist = Artist::new(&Stock::default());
    let image = artist
        .picture(&[&nodes[0]], &shot, &Look::default())
        .unwrap();
    let photo = develop(&image);
    assert_eq!((image.width(), image.height()), (60, 30));
    assert!(photo.is((29, 29), "#FF0000") && photo.is((30, 29), "#0000FF"));
}
