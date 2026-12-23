//
//  Zoba
//  words_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for whether words can be read.

use serde_json::{Value as Json, json};

use super::*;
use crate::testing::wrong;

fn card(children: &Json) -> Json {
    json!({"id": "aaaaaaa1", "type": "frame", "name": "Card", "w": 200, "h": 200,
           "fill": "#FFFFFF", "children": children})
}

fn text(id: &str, words: &str, x: f64, y: f64) -> Json {
    json!({"id": id, "type": "text", "name": id, "text": words, "x": x, "y": y, "size": 16})
}

#[test]
fn words_that_run_out_of_a_card_are_found() {
    let long = "The rent for January is due on Friday";
    let found = wrong(&[card(&json!([text("aaaaaaa2", long, 20.0, 20.0)]))]);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        found[0].contains("past the right edge of \"Card\" (`aaaaaaa1`)"),
        "{found:?}"
    );
    assert!(!found[0].contains("cuts"));
    assert!(wrong(&[card(&json!([text("aaaaaaa2", "Rent", 20.0, 20.0)]))]).is_empty());
}

#[test]
fn words_that_need_more_lines_than_fit_are_found() {
    let words = "The rent for January is due on Friday, and the car on Monday";
    let layer = |h: Json| {
        card(
            &json!([{"id": "aaaaaaa2", "type": "text", "name": "About", "text": words,
                      "x": 10, "y": 10, "w": 120, "h": h, "size": 16, "lineHeight": 1.5}]),
        )
    };
    let found = wrong(&[layer(json!(40))]);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        found[0].contains("lines need") && found[0].contains("it is 40 tall"),
        "{found:?}"
    );
    assert!(wrong(&[layer(json!("hug"))]).is_empty());
    // Letters fit, though the space around their line doesn't.
    let tight = json!([{"id": "aaaaaaa2", "type": "text", "text": "Pay", "x": 10, "y": 10,
                        "h": 16, "size": 16, "lineHeight": 1.5, "vAlign": "middle"}]);
    assert!(wrong(&[card(&tight)]).is_empty());
}

#[test]
fn a_word_that_is_broken_in_two_is_found() {
    let narrow = |words: &str| {
        card(
            &json!([{"id": "aaaaaaa2", "type": "text", "text": words, "x": 10, "y": 10,
                      "w": 60, "size": 16}]),
        )
    };
    let found = wrong(&[narrow("your Subscriptions here")]);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        found[0].contains("\"Subscriptions\" is broken in two"),
        "{found:?}"
    );
    assert!(wrong(&[narrow("one two three four")]).is_empty());
    // These break between any two letters.
    assert!(wrong(&[narrow("家賃は金曜日が期限です")]).is_empty());
}

#[test]
fn words_over_words_are_found() {
    let over = json!([
        text("aaaaaaa2", "Cloud storage", 10.0, 10.0),
        text("aaaaaaa3", "Wed 29", 60.0, 12.0)
    ]);
    let found = wrong(&[card(&over)]);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].contains("its words are drawn over those of"));
    let beside = json!([
        text("aaaaaaa2", "Rent", 10.0, 10.0),
        text("aaaaaaa3", "Wed 29", 90.0, 10.0),
        text("aaaaaaa4", "Right under it", 10.0, 28.0)
    ]);
    assert!(wrong(&[card(&beside)]).is_empty());
    // The same words again are a shadow.
    let shadow = json!([
        text("aaaaaaa2", "Rent", 10.0, 10.0),
        text("aaaaaaa3", "Rent", 12.0, 12.0)
    ]);
    assert!(wrong(&[card(&shadow)]).is_empty());
}

#[test]
fn a_dialog_may_cover_words_but_a_plain_shape_may_not() {
    let cover = |children: Json| {
        json!([text("aaaaaaa2", "Rent", 10.0, 10.0),
               {"id": "aaaaaaa3", "type": "frame", "name": "Panel", "x": 0, "y": 0, "w": 120,
                "h": 60, "fill": "#F2F2F0", "children": children}])
    };
    let found = wrong(&[card(&cover(json!([])))]);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        found[0].contains("because \"Panel\" (`aaaaaaa3`) is drawn over them"),
        "{found:?}"
    );
    let dialog = cover(json!([text("aaaaaaa4", "Delete it?", 10.0, 12.0)]));
    assert!(wrong(&[card(&dialog)]).is_empty());
}

#[test]
fn tiny_words_and_left_over_ones_are_found() {
    let all = json!([
        {"id": "aaaaaaa2", "type": "text", "text": "tiny", "x": 10, "y": 10, "size": 7},
        text("aaaaaaa3", "Lorem ipsum dolor sit", 10.0, 40.0),
        text("aaaaaaa4", "Hi undefined", 10.0, 70.0),
        text("aaaaaaa5", "It must not say undefined", 5.0, 100.0),
        text("aaaaaaa6", "BaNaNa", 10.0, 130.0),
    ]);
    let found = wrong(&[card(&all)]);
    assert_eq!(found.len(), 3, "{found:?}");
    assert!(found[0].contains("\"Lorem ipsum\""));
    assert!(found[1].contains("`aaaaaaa4`") && found[1].contains("\"undefined\""));
    assert!(found[2].contains("smaller than 9"));
}

#[test]
fn words_are_only_found_as_words() {
    assert!(says("a NaN b", "NaN"));
    assert!(says("NaN", "NaN"));
    assert!(!says("BaNaNa", "NaN"));
    assert!(!says("nothing", "NaN"));
}
