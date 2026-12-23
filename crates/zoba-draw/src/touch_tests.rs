//
//  Zoba
//  touch_tests.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for what is at a point.

use serde_json::{Value as Json, json};

use crate::{Artist, Stock, testing::stage};

/// Whether a layer is at each of these points.
fn at(layer: &Json, near: f64, points: &[(f64, f64)]) -> Vec<bool> {
    let node = stage(std::slice::from_ref(layer)).remove(0);
    let mut artist = Artist::new(&Stock::default());
    points
        .iter()
        .map(|(x, y)| artist.touches(&node, *x, *y, near))
        .collect()
}

#[test]
fn only_what_can_be_seen_is_there() {
    let middle = &[(20.0, 20.0), (50.0, 20.0)];
    let filled = json!({"type": "rect", "w": 40, "h": 40, "fill": "#17231F"});
    assert_eq!(at(&filled, 0.0, middle), [true, false]);
    for fill in [
        json!(null),
        json!("#17231F00"),
        json!({"paint": "solid", "color": "#17231F", "opacity": 0}),
    ] {
        let clear = json!({"type": "rect", "w": 40, "h": 40, "fill": fill});
        assert_eq!(at(&clear, 0.0, middle), [false, false], "{fill}");
    }
    let group = json!({"type": "group", "children": [filled]});
    assert_eq!(at(&group, 0.0, middle), [false, false]);
}

#[test]
fn a_shape_is_where_its_outline_is() {
    let circle = json!({"type": "ellipse", "w": 40, "h": 40, "fill": "#17231F"});
    assert_eq!(at(&circle, 0.0, &[(20.0, 20.0), (2.0, 2.0)]), [true, false]);
    let ring = json!({"type": "ellipse", "w": 40, "h": 40, "hole": 0.5, "fill": "#17231F"});
    assert_eq!(at(&ring, 0.0, &[(20.0, 20.0), (20.0, 3.0)]), [false, true]);
    let joined = json!({"type": "group", "combine": "subtract", "fill": "#17231F", "children": [
        {"type": "rect", "w": 40, "h": 40},
        {"type": "rect", "w": 20, "h": 40},
    ]});
    assert_eq!(
        at(&joined, 0.0, &[(10.0, 20.0), (30.0, 20.0)]),
        [false, true]
    );
}

#[test]
fn a_border_can_be_hit_from_nearby() {
    let points = &[
        (20.0, 20.0),
        (1.0, 20.0),
        (3.0, 20.0),
        (-1.0, 20.0),
        (-3.0, 20.0),
    ];
    let border = |align: &str| {
        json!({"type": "rect", "w": 40, "h": 40,
               "stroke": {"fill": "#17231F", "width": 2, "align": align}})
    };
    assert_eq!(
        at(&border("inside"), 0.0, points),
        [false, true, false, false, false]
    );
    assert_eq!(
        at(&border("outside"), 0.0, points),
        [false, false, false, true, false]
    );
    assert_eq!(
        at(&border("center"), 0.0, points),
        [false, true, false, true, false]
    );
    assert_eq!(
        at(&border("inside"), 2.0, points),
        [false, true, true, true, false]
    );
    let line = json!({"type": "path", "d": "M0 0L40 0", "w": 40, "h": 0,
                      "stroke": {"fill": "#17231F", "width": 1}});
    let points = &[(20.0, 0.0), (20.0, 3.0), (20.0, 9.0), (60.0, 0.0)];
    assert_eq!(at(&line, 4.0, points), [true, true, false, false]);
}

#[test]
fn words_and_icons_are_easy_to_hit() {
    let text = json!({"type": "text", "text": "i i", "size": 40});
    assert_eq!(at(&text, 0.0, &[(15.0, 5.0), (15.0, 90.0)]), [true, false]);
    let icon = json!({"type": "icon", "icon": "x"});
    assert_eq!(
        at(&icon, 1.0, &[(12.0, 2.0), (-0.5, 0.0), (-3.0, 0.0)]),
        [true, true, false]
    );
    let missing = json!({"type": "frame", "w": 30, "h": 30});
    assert_eq!(at(&missing, 0.0, &[(12.0, 2.0)]), [false]);
}

#[test]
fn an_outline_has_an_inside_without_a_fill() {
    let nodes = stage(&[
        json!({"type": "ellipse", "w": 40, "h": 40}),
        json!({"type": "script", "w": 40, "h": 40}),
    ]);
    let mut artist = Artist::new(&Stock::default());
    assert!(artist.encloses(&nodes[0], 20.0, 20.0) && !artist.encloses(&nodes[0], 1.0, 1.0));
    assert!(artist.encloses(&nodes[1], 1.0, 1.0) && !artist.encloses(&nodes[1], 41.0, 1.0));
}
