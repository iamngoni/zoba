//
//  Zoba
//  picker_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for the magnifier. It is laid over a small part of the screen, which
//! has the colour of whatever is there.

use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

use super::*;

const PART: Area = Area {
    x: 0,
    y: 0,
    width: 300,
    height: 200,
};

fn glass(shot: Sheet, at: POINT) -> Glass {
    Glass {
        shot,
        area: PART,
        at: Cell::new(at),
        picked: Cell::new(None),
        is_done: Cell::new(false),
    }
}

fn tell(window: HWND, what: u32, w: usize, at: (i16, i16)) {
    let place = i32::from(at.1) << 16 | i32::from(at.0) & 0xFFFF;
    let place = LPARAM(isize::try_from(place).unwrap());
    // SAFETY: the window is open, and only told something.
    unsafe { PostMessageW(Some(window), what, WPARAM(w), place) }.unwrap();
}

#[test]
fn a_click_takes_the_colour_that_is_there() {
    let glass = glass(shoot(PART).unwrap(), POINT::default());
    let there = glass.color_at(POINT { x: 40, y: 30 });
    assert!(there.is_some());
    assert_eq!(glass.color_at(POINT { x: 4000, y: 30 }), None);
    let picked = over(PART, |window| {
        tell(window, WM_MOUSEMOVE, 0, (40, 30));
        tell(window, WM_LBUTTONDOWN, 0, (40, 30));
    });
    assert!(picked.unwrap().is_some());
}

#[test]
fn escape_and_the_right_button_take_nothing() {
    let keys = [
        (WM_KEYDOWN, usize::from(VK_ESCAPE.0)),
        (WM_RBUTTONDOWN, 0),
        (WM_CLOSE, 0),
    ];
    for (what, w) in keys {
        let picked = over(PART, |window| tell(window, what, w, (10, 10)));
        assert_eq!(picked.unwrap(), None);
    }
}

#[test]
fn the_glass_is_drawn_over_the_picture() {
    let own = glass(shoot(PART).unwrap(), POINT { x: 150, y: 100 });
    let sheet = Sheet::new(own.shot.dc, PART.width, PART.height).unwrap();
    let whole = RECT {
        left: 0,
        top: 0,
        right: PART.width,
        bottom: PART.height,
    };
    own.draw(sheet.dc, whole).unwrap();
    // Light around the pixel that would be taken.
    let corner = POINT {
        x: 150 - GLASS / 2 + SEEN / 2 * TIMES,
        y: 100 - GLASS / 2 + SEEN / 2 * TIMES,
    };
    let drawn = glass(sheet, POINT::default());
    assert_eq!(drawn.color_at(corner), Some([255, 255, 255]));
    let nothing = RECT::default();
    drawn.draw(drawn.shot.dc, nothing).unwrap();
}

#[test]
fn places_left_of_the_first_screen_are_less_than_nothing() {
    assert_eq!(low(0xFFFF), -1);
    assert_eq!(low(0x0005_0007), 7);
    assert_eq!(low(0x0005_0007 >> 16), 5);
}
