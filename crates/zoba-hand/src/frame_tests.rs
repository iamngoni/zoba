//
//  Zoba
//  frame_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use serde_json::json;
use zoba_doc::testing::path;

use super::*;
use crate::testing::view;

const ALL: Handles = Handles {
    size: true,
    turn: true,
    round: Some([0.0; 4]),
};

fn hold(frame: &Frame, zoom: f64, at: (f64, f64)) -> Option<Hold> {
    let camera = Camera {
        x: 0.0,
        y: 0.0,
        zoom,
    };
    frame.hold(&camera, at, &ALL)
}

#[test]
fn it_is_turned_the_way_one_layer_is() {
    let view = view(&[
        json!({"id": "turned00", "type": "rect", "x": 100, "y": 100, "w": 100, "h": 40,
            "rotate": 90, "fill": "#FFFFFF"}),
        json!({"id": "straight", "type": "rect", "x": 0, "y": 0, "w": 10, "h": 10,
            "fill": "#FFFFFF"}),
        json!({"id": "hidden00", "type": "rect", "hidden": true}),
    ]);
    let one = Frame::around(&view, &[path("turned00")]).unwrap();
    assert_eq!((one.w, one.h), (100.0, 40.0));
    assert!((one.angle() - 90.0).abs() < 1e-6);
    let bounds = one.bounds();
    assert!((bounds.x - 130.0).abs() < 1e-6 && (bounds.w - 40.0).abs() < 1e-6);
    // Its own right side is at the bottom now.
    let (x, y) = one.at(Grip::new(1, 0));
    assert!((x - 150.0).abs() < 1e-6 && (y - 170.0).abs() < 1e-6);
    assert!(one.holds((150.0, 160.0)) && !one.holds((110.0, 120.0)));

    let both = Frame::around(&view, &["turned00", "straight", "hidden00"].map(path)).unwrap();
    assert_eq!(both.angle(), 0.0);
    assert!((both.bounds().right() - 170.0).abs() < 1e-6);
    assert_eq!(Frame::around(&view, &[path("hidden00")]), None);
    assert_eq!(Frame::around(&view, &[]), None);
}

#[test]
fn it_can_be_taken_hold_of() {
    let frame = Frame::from(Rect::new(100.0, 100.0, 200.0, 100.0));
    let size = |across, down| Some(Hold::Size(Grip::new(across, down)));
    assert_eq!(hold(&frame, 1.0, (103.0, 98.0)), size(-1, -1));
    assert_eq!(hold(&frame, 1.0, (300.0, 205.0)), size(1, 1));
    assert_eq!(hold(&frame, 1.0, (200.0, 97.0)), size(0, -1));
    assert_eq!(hold(&frame, 1.0, (302.0, 150.0)), size(1, 0));
    assert_eq!(hold(&frame, 1.0, (200.0, 150.0)), None);
    assert_eq!(
        hold(&frame, 1.0, (315.0, 212.0)),
        Some(Hold::Turn(Grip::new(1, 1)))
    );
    assert_eq!(hold(&frame, 1.0, (340.0, 212.0)), None);
    assert_eq!(
        hold(&frame, 1.0, (114.0, 114.0)),
        Some(Hold::Round(Grip::new(-1, -1)))
    );
    // Closer by, handles stay as large on the canvas.
    assert_eq!(hold(&frame, 3.0, (303.0, 298.0)), size(-1, -1));
    assert_eq!(hold(&frame, 3.0, (320.0, 320.0)), None);
    let bare = Handles::default();
    assert_eq!(frame.hold(&Camera::default(), (100.0, 100.0), &bare), None);
}

#[test]
fn a_small_box_can_still_be_moved() {
    let frame = Frame::from(Rect::new(100.0, 100.0, 12.0, 12.0));
    assert_eq!(hold(&frame, 1.0, (106.0, 106.0)), None);
    let corner = hold(&frame, 1.0, (97.0, 97.0));
    assert_eq!(corner, Some(Hold::Size(Grip::new(-1, -1))));
    // And it has no handles inside.
    assert!(!frame.is_roomy(&Camera::default()));
    // A line has no height at all.
    let line = Frame::from(Rect::new(100.0, 100.0, 50.0, 0.0));
    assert!(matches!(
        hold(&line, 1.0, (100.0, 100.0)),
        Some(Hold::Size(_))
    ));
}

#[test]
fn grips_know_where_they_are() {
    let corner = Grip::new(1, -1);
    assert_eq!(corner.of(30.0, 10.0), (30.0, 0.0));
    assert_eq!(corner.opposite(), Grip::new(-1, 1));
    assert_eq!(corner.angle(), -45.0);
    assert_eq!(Grip::new(0, 1).of(30.0, 10.0), (15.0, 10.0));
    // A handle that rounds a corner is never past the middle.
    let frame = Frame::from(Rect::new(0.0, 0.0, 200.0, 100.0));
    let camera = Camera::default();
    assert_eq!(
        frame.round_handle(&camera, Grip::CORNERS[2], 0.0),
        (186.0, 86.0)
    );
    assert_eq!(
        frame.round_handle(&camera, Grip::CORNERS[2], 900.0),
        (150.0, 50.0)
    );
}
