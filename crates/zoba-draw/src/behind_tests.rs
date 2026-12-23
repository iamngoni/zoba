//
//  Zoba
//  behind_tests.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for what is behind layers, by drawing the same page both ways.

#![allow(clippy::unwrap_used, reason = "tests may be blunt")]

use serde_json::{Value as Json, json};
use skia_safe::surfaces;
use zoba_doc::Rect;
use zoba_file::{Asset, Color};

use super::*;
use crate::{
    Stock,
    testing::{Photo, develop, stage_with},
};

/// Draws a page with pictures of what is behind its layers, and again by
/// reading it back. They should look the same.
fn compare(assets: &[Asset], layers: &[Json]) -> Photo {
    let nodes = stage_with(assets, layers);
    let nodes: Vec<_> = nodes.iter().collect();
    let shot = Shot {
        area: Rect::new(0.0, 0.0, 100.0, 100.0),
        scale: 1.0,
        background: Some(Color::WHITE),
    };
    let look = Look::default();
    let mut artist = Artist::new(&Stock::default());
    let mut surface = surfaces::raster_n32_premul((100, 100)).unwrap();
    surface.canvas().clear(skia_safe::Color::WHITE);
    artist
        .write(surface.canvas(), &nodes, &shot, &look)
        .unwrap();
    assert!(!artist.has_halted() && artist.backs.seen.is_empty());
    let written = develop(&surface.image_snapshot());
    let drawn = develop(&artist.picture(&nodes, &shot, &look).unwrap());
    let mut wrong = Vec::new();
    for y in 0..100 {
        for x in 0..100 {
            let (one, other) = (written.at(x, y), drawn.at(x, y));
            // Edges fall between pixels in one and not in the other.
            if one.iter().zip(other).any(|(a, b)| a.abs_diff(b) > 24) {
                wrong.push((x, y));
            }
        }
    }
    assert!(wrong.len() < 150, "{} pixels: {wrong:?}", wrong.len());
    written
}

fn stripes() -> Vec<Json> {
    (0..5)
        .map(|n| json!({"type": "rect", "x": n * 20, "w": 10, "h": 100, "fill": "#000000"}))
        .collect()
}

#[test]
fn a_blur_behind_a_layer_is_put_in_its_place() {
    let mut layers = stripes();
    layers.push(json!({
        "type": "frame", "x": 20, "y": 20, "w": 60, "h": 60, "radius": 10, "fill": "#FF000040",
        "effects": [{"effect": "backdrop-blur", "radius": 12}],
        "children": [{"type": "rect", "x": 20, "y": 20, "w": 20, "h": 20, "fill": "#00FF00"}],
    }));
    layers.push(json!({"type": "rect", "y": 90, "w": 100, "h": 10, "fill": "#0000FF"}));
    let photo = compare(&[], &layers);
    assert!(photo.is((50, 50), "#00FF00") && photo.is((50, 95), "#0000FF"));
    let [_, green, _, _] = photo.at(30, 70);
    assert!((70..130).contains(&green), "blurred: {green}");
}

#[test]
fn glass_deep_in_a_page_is_put_in_its_place() {
    let mut layers = stripes();
    layers.push(json!({
        "type": "frame", "x": 10, "y": 10, "w": 80, "h": 80, "clip": true,
        "stroke": {"width": 2, "fill": "#FF0000"},
        "children": [
            {"type": "ellipse", "mask": true, "w": 80, "h": 80, "fill": "#FFFFFF80"},
            {"type": "rect", "w": 80, "h": 80, "fill": "#FFFF00"},
            {"type": "group", "x": 20, "y": 20, "children": [
                {"type": "rect", "w": 40, "h": 40, "radius": 12, "effects": [
                    {"effect": "glass", "refraction": 10, "depth": 8, "tint": "#0000FF40"},
                ]},
            ]},
        ],
    }));
    compare(&[], &layers);
}

#[test]
fn a_shader_that_reads_the_page_is_put_in_its_place() {
    let source = "/** @backdrop */ uniform sampler2D view; uniform vec2 u_resolution;\n\
        void main() { gl_FragColor = texture2D(view, gl_FragCoord.xy / u_resolution).bgra; }";
    let asset = Asset::text("a.glsl", "x-shader/x-fragment", source);
    let id = asset.id.as_str();
    let fill = json!({"paint": "shader", "asset": id});
    let layers = [
        json!({"type": "rect", "w": 100, "h": 100, "fill": "#FF0000"}),
        json!({"type": "ellipse", "x": 5, "y": 5, "w": 40, "h": 40, "fill": fill}),
        json!({"type": "text", "x": 50, "y": 5, "text": "\u{2588}\u{2588}", "size": 30, "fill": fill}),
        json!({"type": "rect", "x": 5, "y": 55, "w": 40, "h": 40, "fill": "#00FF00",
            "effects": [{"effect": "shader", "asset": id}]}),
        json!({"type": "rect", "x": 55, "y": 55, "w": 40, "h": 40,
            "stroke": {"width": 10, "fill": fill}}),
        json!({"type": "rect", "w": 100, "h": 100, "opacity": 0,
            "effects": [{"effect": "backdrop-blur", "radius": 12}]}),
    ];
    let photo = compare(&[asset], &layers);
    assert!(photo.is((25, 25), "#0000FF"), "{:?}", photo.at(25, 25));
    assert!(photo.is((65, 20), "#0000FF"), "{:?}", photo.at(65, 20));
    assert!(photo.is((25, 75), "#0000FF"), "{:?}", photo.at(25, 75));
    assert!(photo.is((50, 50), "#FF0000"));
}
