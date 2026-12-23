//
//  Zoba
//  stand_in_tests.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for web pages, and for what can't be shown.

#![allow(
    clippy::unwrap_used,
    clippy::needless_pass_by_value,
    reason = "tests may be blunt"
)]

use std::sync::Arc;

use serde_json::json;
use skia_safe::{Color as Ink, surfaces};
use zoba_doc::Shape;

use super::*;
use crate::{
    Shot, Stock,
    testing::{Photo, develop, photo, photo_with, stage},
};

/// How many pixels of a part of a picture aren't the colour of its corner.
fn marks(photo: &Photo, (left, top, right, bottom): (usize, usize, usize, usize)) -> usize {
    let ground = photo.at(left, top);
    let line = |y| (left..right).filter(move |x| photo.at(*x, y) != ground);
    (top..bottom).map(|y| line(y).count()).sum()
}

fn web(more: serde_json::Value) -> serde_json::Value {
    let mut layer = json!({"type": "web", "url": "https://example.com/", "w": 100, "h": 100});
    for (key, value) in more.as_object().unwrap() {
        layer[key] = value.clone();
    }
    layer
}

#[test]
fn a_web_page_shows_its_address_until_it_is_open() {
    let page = photo(&[web(json!({"radius": 30}))]);
    assert!(page.is((50, 5), "#F4F4F5") && page.is((2, 2), "#FFFFFF"));
    assert!(marks(&page, (30, 20, 70, 50)) > 50, "a globe");
    assert!(marks(&page, (10, 60, 90, 80)) > 100, "an address");
    let small = photo(&[web(json!({"w": 40, "h": 40}))]);
    assert!(marks(&small, (8, 8, 32, 32)) > 20, "only a globe");
    let own = photo(&[web(json!({"fill": "#0000FF"}))]);
    assert!(own.is((50, 5), "#0000FF"));
}

#[test]
fn a_web_page_shows_what_it_looks_like_now() {
    let mut surface = surfaces::raster_n32_premul((200, 200)).unwrap();
    surface.canvas().clear(Ink::GREEN);
    let page = surface.image_snapshot();
    let look = Look {
        live: &|node| matches!(node.shape, Shape::Web { .. }).then(|| page.clone()),
        ..Look::default()
    };
    let photo = photo_with(&[web(json!({"radius": 30}))], 1.0, &look);
    assert!(photo.is((50, 50), "#00FF00") && photo.is((2, 2), "#FFFFFF"));
}

/// A layer that can't be shown.
fn absent(w: f64, h: f64) -> Photo {
    let mut nodes = stage(&[json!({"type": "rect", "w": w, "h": h})]);
    nodes[0].shape = Shape::Missing(Arc::from("its component isn't here"));
    let shot = Shot {
        area: zoba_doc::Rect::new(0.0, 0.0, 100.0, 100.0),
        scale: 1.0,
        background: Some(Color::WHITE),
    };
    let mut artist = Artist::new(&Stock::default());
    develop(
        &artist
            .picture(&[&nodes[0]], &shot, &Look::default())
            .unwrap(),
    )
}

#[test]
fn what_is_missing_says_why() {
    let large = absent(100.0, 60.0);
    assert!(large.is((50, 4), "#FDF1EF"), "{:?}", large.at(50, 4));
    assert!(marks(&large, (10, 8, 90, 52)) > 100, "words");
    assert!(marks(&large, (0, 0, 100, 1)) > 20, "a dashed edge");
    let small = absent(30.0, 20.0);
    assert_eq!(marks(&small, (4, 4, 26, 16)), 0, "no room for words");
}
