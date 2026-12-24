//
//  Zoba
//  score_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use skia_safe::Color;
use zoba_draw::Format;

use super::*;
use crate::testing::{drawn, paint};

#[test]
fn the_mac_says_how_beautiful_a_photo_is() {
    let picture = drawn((320, 240), Color::from_rgb(40, 90, 160), |canvas| {
        canvas.draw_circle((160.0, 120.0), 60.0, &paint(Color::from_rgb(250, 200, 40)));
    });
    let score = score(&picture.file(Format::Jpeg(90)).unwrap());
    // Older Macs don't know.
    if AnyClass::get(c"VNCalculateImageAestheticsScoresRequest").is_some() {
        assert!((-1.0..=1.0).contains(&score.unwrap()), "{score:?}");
    } else {
        assert_eq!(score, None);
    }
}

#[test]
fn what_isnt_a_picture_has_no_beauty() {
    assert_eq!(score(b"bread"), None);
    assert_eq!(score(b""), None);
}
