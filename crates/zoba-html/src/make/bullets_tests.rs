//
//  Zoba
//  bullets_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for the signs beside the items of lists.

use super::*;
use crate::testing::gallery;

#[test]
fn signs_are_where_chrome_draws_them() {
    // The letters of Arial at 16 are 18 high, 14 of that above their line.
    let letters = Rect::new(10.0, 100.0, 5.0, 18.0);
    let place = |sign: Sign| {
        let own = sign.place(&letters, 14.0, 16.0);
        [own.x, own.y, own.w, own.h]
    };
    for sign in [Sign::Disc, Sign::Circle, Sign::Square] {
        assert_eq!(place(sign), [11.0, 107.0, 5.0, 5.0]);
    }
    let [x, y, w, h] = place(Sign::Open);
    assert!((w - 10.56).abs() < 1e-9 && (h - w).abs() < 1e-9 && (x - 10.0).abs() < 1e-9);
    assert!((y + h - 114.0).abs() < 1e-9, "on the line");
}

#[test]
fn only_some_signs_are_drawn() {
    for (name, wanted) in [
        ("disc", Some(Sign::Disc)),
        ("circle", Some(Sign::Circle)),
        ("square", Some(Sign::Square)),
        ("disclosure-open", Some(Sign::Open)),
        ("disclosure-closed", Some(Sign::Closed)),
        ("decimal", None),
        ("\"– \"", None),
    ] {
        assert_eq!(Sign::named(name), wanted, "{name}");
    }
}

#[test]
fn lists_and_what_folds_have_signs() {
    gallery("folds", |own| {
        let bullets = own.all(&|own| own["name"] == "Bullet");
        let kinds: Vec<_> = bullets
            .iter()
            .map(|own| own["type"].as_str().unwrap())
            .collect();
        assert_eq!(kinds, ["path", "path", "rect", "rect", "rect"]);
        assert_ne!(bullets[0]["d"], bullets[1]["d"], "folded, and open");
        assert_eq!(bullets[2]["fill"]["paint"], "image");
        assert_eq!(bullets[4]["fill"], "#111111");
        assert!(!own.names().iter().any(|own| own.contains("Nobody")));
    });
    gallery("bullets", |own| {
        let bullets = own.all(&|own| own["name"] == "Bullet");
        assert!(bullets.iter().any(|own| own["type"] == "ellipse"));
        assert!(bullets.iter().any(|own| own["stroke"]["align"] == "center"));
    });
}
