//
//  Zoba
//  setting_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for saying where words are.

use serde_json::{Value as Json, json};

use super::*;
use crate::{Stock, testing::stage};

fn setting(layer: &Json) -> Setting {
    let nodes = stage(std::slice::from_ref(layer));
    Artist::new(&Stock::default()).setting(&nodes[0])
}

#[test]
fn each_line_says_where_it_is() {
    let set = setting(&json!({
        "type": "text", "text": "one\ntwo two", "size": 20, "lineHeight": 1.5,
        "w": 200, "h": 100, "textAlign": "right", "vAlign": "bottom",
    }));
    assert_eq!(set.lines.len(), 2);
    assert_eq!(set.stretches.len(), 2);
    let [first, second] = &set.stretches[..] else {
        panic!("{set:?}");
    };
    assert_eq!((first.line, second.line), (0, 1));
    assert!((first.place.h - 30.0).abs() < 0.01, "{first:?}");
    assert!((second.place.bottom() - 100.0).abs() < 0.01, "{second:?}");
    assert!((first.place.right() - 200.0).abs() < 1.0, "{first:?}");
    assert!(second.place.w > first.place.w);
    assert!(first.baseline > first.place.y && first.baseline < first.place.bottom());
}

#[test]
fn styles_in_a_line_are_told_apart() {
    let set = setting(&json!({
        "type": "text", "w": 400,
        "runs": [{"text": "Due "}, {"text": "today", "weight": 700}, {"text": " 🎉 yes"}],
    }));
    // The emoji is in another font, but still the same words.
    let runs: Vec<_> = set.stretches.iter().map(|stretch| stretch.run).collect();
    assert_eq!(runs, [0, 1, 2]);
    let places: Vec<_> = set.stretches.iter().map(|stretch| stretch.place).collect();
    assert!(places[0].right() <= places[1].x + 6.0);
    assert!(places[1].right() <= places[2].x + 6.0);
}

#[test]
fn only_text_has_words() {
    let set = setting(&json!({"type": "rect", "w": 10, "h": 10}));
    assert_eq!(set, Setting::default());
}

#[test]
fn spaces_around_words_do_not_count() {
    let bare = setting(&json!({"type": "text", "text": "Rent", "size": 20}));
    let padded = setting(&json!({"type": "text", "text": "   Rent  \n ", "size": 20}));
    let (bare, padded) = (bare.stretches, padded.stretches);
    assert_eq!((bare.len(), padded.len()), (1, 1), "{padded:?}");
    assert!((bare[0].place.w - padded[0].place.w).abs() < 0.01);
    assert!(padded[0].place.x > bare[0].place.x + 5.0);
}
