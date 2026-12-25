//
//  Zoba
//  look_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use skia_safe::Color;
use zoba_draw::Format;

use super::*;
use crate::testing::{drawn, paint};

#[test]
fn the_mac_says_what_it_sees() {
    let sunset = drawn((320, 240), Color::from_rgb(240, 120, 60), |canvas| {
        canvas.draw_circle((160.0, 150.0), 30.0, &paint(Color::from_rgb(255, 240, 180)));
        let sea = skia_safe::Rect::from_xywh(0.0, 160.0, 320.0, 80.0);
        canvas.draw_rect(sea, &paint(Color::from_rgb(60, 40, 90)));
    });
    let look = look(&sunset.file(Format::Jpeg(90)).unwrap());
    // Older Macs don't know how beautiful something is.
    if AnyClass::get(c"VNCalculateImageAestheticsScoresRequest").is_some() {
        assert!((-1.0..=1.0).contains(&look.score.unwrap()), "{look:?}");
    } else {
        assert_eq!(look.score, None);
    }
    assert!(!look.things.is_empty());
    for (name, sure) in &look.things {
        assert!(THINGS.contains(name), "{name}");
        assert!((SURE..=1.0).contains(sure), "{name} {sure}");
    }
    assert!(THINGS.len() > 1_000);
}

#[test]
fn many_may_look_at_once() {
    let picture = drawn((200, 150), Color::from_rgb(200, 180, 90), |canvas| {
        canvas.draw_circle((90.0, 70.0), 40.0, &paint(Color::from_rgb(120, 60, 20)));
    });
    let file = picture.file(Format::Jpeg(85)).unwrap();
    std::thread::scope(|scope| {
        for _ in 0..24 {
            scope.spawn(|| {
                assert!(!look(&file).things.is_empty());
                assert!(crate::mask::mask(&picture).is_ok_and(|own| own.len() == 200 * 150));
            });
        }
    });
}

#[test]
fn there_is_nothing_in_what_isnt_a_picture() {
    for file in [&b"bread"[..], b""] {
        let look = look(file);
        assert!(look.score.is_none() && look.things.is_empty());
    }
}
