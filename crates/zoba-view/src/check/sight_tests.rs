//
//  Zoba
//  sight_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for what is left of words once everything is drawn.

use proptest::prelude::*;
use zoba_draw::Stock;

use super::*;
use crate::testing::view;

fn walk_of(layer: serde_json::Value, look: impl FnOnce(&Walk<'_>)) {
    let view = view(&[layer]);
    let laid = view.top("aaaaaaa1".parse().unwrap()).unwrap();
    let mut artist = Artist::new(&Stock::default());
    look(&Walk::through(&laid, &mut artist, &mut Vec::new()));
}

#[test]
fn a_cover_takes_away_what_it_is_over() {
    let layer = serde_json::json!({
        "id": "aaaaaaa1", "type": "frame", "w": 300, "h": 200, "fill": "#FFFFFF", "children": [
            {"id": "aaaaaaa2", "type": "text", "x": 0, "y": 20, "text": "A long line of words"},
            {"id": "aaaaaaa3", "type": "rect", "x": 0, "y": 0, "w": 50, "h": 100,
             "fill": "#000000"},
            {"id": "aaaaaaa4", "type": "ellipse", "x": 60, "y": 0, "w": 9, "h": 100,
             "fill": "#000000"},
        ],
    });
    walk_of(layer, |walk| {
        let [sight] = &walk.sights[..] else {
            panic!("{walk:?}");
        };
        assert!((sight.seen.x - 50.0).abs() < 0.01, "{sight:?}");
        assert!(sight.covered_by.is_none());
        // The ellipse is there too, but nobody knows what it hides.
        let hides: Vec<bool> = sight.over.iter().map(|(_, hides)| *hides).collect();
        assert_eq!(hides, [true, false]);
        assert!(!sight.is_changed);
    });
}

#[test]
fn masks_and_frames_cut_words_off() {
    let layer = serde_json::json!({
        "id": "aaaaaaa1", "type": "frame", "w": 300, "h": 200, "children": [
            {"id": "aaaaaaa2", "type": "rect", "w": 40, "h": 100, "fill": "#000000", "mask": true},
            {"id": "aaaaaaa3", "type": "text", "x": 0, "y": 20, "text": "A long line of words"},
        ],
    });
    walk_of(layer, |walk| {
        assert!((walk.sights[0].seen.right() - 40.0).abs() < 0.01);
        assert!(
            walk.sights[0]
                .out
                .is_some_and(|out| out.is_cut && out.edge == Edge::Right)
        );
    });
}

fn rect() -> impl Strategy<Value = Rect> {
    (0.0..50.0_f64, 0.0..50.0_f64, 1.0..50.0_f64, 1.0..50.0_f64)
        .prop_map(|(x, y, w, h)| Rect::new(x, y, w, h))
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 256,
        rng_seed: proptest::test_runner::RngSeed::Fixed(0x20C6),
        ..ProptestConfig::default()
    })]

    /// What is left is part of what there was, and nothing is taken away that
    /// isn't covered.
    #[test]
    fn only_what_is_covered_goes(own in rect(), over in rect()) {
        let left = without(&own, &over);
        prop_assert!(left.x >= own.x - 0.6 && left.right() <= own.right() + 0.6);
        prop_assert!(left.y >= own.y - 0.6 && left.bottom() <= own.bottom() + 0.6);
        let gone = own.w * own.h - left.w.max(0.0) * left.h.max(0.0);
        let covered = shared(&own, &over);
        // Half a unit at each side counts as covered.
        prop_assert!(gone <= (covered.w + 1.0) * (covered.h + 1.0) + 0.01);
    }
}
