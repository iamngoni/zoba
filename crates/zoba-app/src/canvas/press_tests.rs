//
//  Zoba
//  press_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use gpui_kit::{bounds, size};

use super::*;
use crate::testing::spot;

#[test]
fn every_pointer_has_one_of_the_macs() {
    for (own, wanted) in [
        (Cursor::Arrow, CursorStyle::Arrow),
        (Cursor::Open, CursorStyle::OpenHand),
        (Cursor::Closed, CursorStyle::ClosedHand),
        (Cursor::Finger, CursorStyle::PointingHand),
        (Cursor::Cross, CursorStyle::Crosshair),
        (Cursor::Words, CursorStyle::IBeam),
        (Cursor::Copy, CursorStyle::DragCopy),
        (Cursor::Turn(40.0), CursorStyle::Arrow),
        (Cursor::Size(0.0), CursorStyle::ResizeLeftRight),
        (Cursor::Size(170.0), CursorStyle::ResizeLeftRight),
        (Cursor::Size(45.0), CursorStyle::ResizeUpLeftDownRight),
        (Cursor::Size(90.0), CursorStyle::ResizeUpDown),
        (Cursor::Size(135.0), CursorStyle::ResizeUpRightDownLeft),
        (Cursor::Size(-45.0), CursorStyle::ResizeUpRightDownLeft),
    ] {
        assert_eq!(style(own), wanted, "{own:?}");
    }
}

#[test]
fn places_are_measured_from_the_canvas() {
    let canvas = bounds(spot(252.0, 82.0), size(px(800.0), px(600.0)));
    assert_eq!(on_canvas(spot(262.0, 80.0), canvas), (10.0, -2.0));
}

#[test]
fn keys_have_the_names_the_hand_knows() {
    let held = Modifiers {
        shift: true,
        platform: true,
        ..Modifiers::default()
    };
    let own = keys(held, true);
    assert!(own.shift && own.command && own.space);
    assert!(!own.alt && !own.control);
}

#[test]
#[cfg(not(target_os = "macos"))]
fn ctrl_is_a_macs_command_as_well() {
    let own = keys(Modifiers::control(), false);
    assert!(own.command && own.control);
}
