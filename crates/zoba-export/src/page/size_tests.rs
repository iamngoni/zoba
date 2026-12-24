//
//  Zoba
//  size_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for which sizes a page says.

use serde_json::{Value as Json, json};

use crate::testing::{Site, home, it};

/// What is said about a frame called "Card" with these layers in it, in a
/// column.
fn card(keys: &Json, layers: &[Json]) -> String {
    let mut card = json!({"type": "frame", "name": "Card", "children": layers});
    for (key, value) in keys.as_object().unwrap() {
        card[key] = value.clone();
    }
    let page = Site::of(&[home(&json!({"layout": "column", "w": 300}), &[card])]);
    page.rule(".card")
}

fn words(text: &str) -> Json {
    json!({"type": "text", "text": text})
}

#[test]
fn a_size_is_said_when_somebody_set_it() {
    let column = json!({"layout": "column"});
    assert_eq!(it(&column, &json!({})), "width: 80px; height: 40px");
    assert_eq!(it(&column, &json!({"w": "fill"})), "height: 40px");
    let limits = json!({"w": "fill", "minW": 20, "maxW": 50, "minH": 8, "maxH": 60});
    assert_eq!(
        it(&json!({"layout": "column", "align": "stretch"}), &limits),
        "min-width: 20px; max-width: 50px; height: 40px"
    );
}

#[test]
fn what_hugs_says_nothing() {
    let padded = json!({"layout": "row", "padding": 8});
    assert_eq!(
        card(&padded, &[words("Rent")]),
        "display: flex; padding: 8px"
    );
    let least = json!({"layout": "row", "minW": 80, "maxW": 200, "minH": 40});
    assert_eq!(
        card(&least, &[words("Rent")]),
        "display: flex; min-width: 80px; max-width: 200px; min-height: 40px"
    );
    // Browsers have nothing to go by when everything says itself where it is.
    let boxed = json!({"type": "rect", "x": 5, "y": 5, "w": 20, "h": 10});
    assert_eq!(
        card(&json!({}), &[boxed]),
        "position: relative; width: 25px; height: 15px"
    );
}

#[test]
fn a_browser_would_make_some_that_hug_bigger() {
    // What fills counts for nothing in a design, and in a browser it does.
    let long = json!({"type": "text", "text": "A much longer line of words", "w": "fill"});
    let column = json!({"layout": "column"});
    let said = card(&column, &[words("Hi"), long.clone()]);
    assert!(said.contains("width: 16px"), "{said}");
    let row = json!({"layout": "row"});
    let said = card(&row, &[words("Hi"), long]);
    assert!(said.contains("width: 16px"), "{said}");
    // The tallest one says how tall a row is, whether it fills or not.
    let tall = json!({"type": "frame", "h": "fill", "layout": "column",
        "children": [words("One\nTwo")]});
    let said = card(&row, &[words("Hi"), tall]);
    assert!(said.contains("height: 19px"), "{said}");
}

#[test]
fn grids_that_share_out_room_say_how_big_they_are() {
    let boxed = json!({"type": "rect", "w": 20, "h": 10});
    let shared = json!({"layout": "grid", "columns": 2});
    let said = card(&shared, &[boxed.clone(), boxed.clone()]);
    assert!(said.contains("width: 40px"), "{said}");
    let own = json!({"layout": "grid", "columns": [20, "hug"]});
    let said = card(&own, &[boxed.clone(), boxed.clone()]);
    assert!(!said.contains(" width:"), "{said}");
    let filled = json!({"type": "rect", "w": 20, "h": "fill"});
    let said = card(&own, &[boxed.clone(), filled]);
    assert!(said.contains(" height: 10px"), "{said}");
    // The same goes for lines that wrap.
    let wraps = json!({"layout": "row", "wrap": true, "w": 50});
    let filled = json!({"type": "rect", "w": 20, "h": "fill"});
    let said = card(&wraps, &[boxed.clone(), boxed.clone(), filled]);
    assert!(said.contains(" height: 10px"), "{said}");
    let said = card(&wraps, &[boxed.clone(), boxed.clone(), boxed]);
    assert!(!said.contains(" height:"), "{said}");
}

#[test]
fn a_turned_layer_takes_the_room_of_its_turned_box() {
    let turned = json!({"type": "rect", "w": 60, "h": 10, "rotate": 90});
    let row = json!({"layout": "row"});
    // It takes 10 by 60, which is what the browser comes to as well.
    let said = card(&row, &[turned, words("Hi")]);
    assert_eq!(said, "display: flex");
}

#[test]
fn a_layer_on_the_page_keeps_its_size() {
    let page = Site::of(
        &[json!({"type": "frame", "name": "Home", "layout": "column",
        "children": [words("Rent")]})],
    );
    let home = "display: flex; flex-direction: column; width: max-content; margin: 0 auto";
    assert_eq!(page.rule(".home"), home);
    let page = Site::of(&[json!({"type": "text", "name": "Rent", "text": "Rent"})]);
    assert!(page.rule(".rent").starts_with("width: max-content; "));
    // There is nothing to fill.
    let page = Site::of(
        &[json!({"type": "frame", "name": "Home", "layout": "column",
        "w": "fill", "children": [words("Rent")]})],
    );
    assert_eq!(page.rule(".home"), home);
}

#[test]
fn sizes_can_follow_variables() {
    use crate::{
        Kind,
        testing::{look_at, themed},
    };
    let layers = [home(
        &json!({"layout": "column"}),
        &[
            json!({"type": "rect", "name": "It", "w": "$side", "h": "$side", "maxH": 10}),
            json!({"type": "text", "name": "Most", "text": "Hi", "maxW": "$side"}),
        ],
    )];
    let doc = themed(&json!({}), &json!({"side": 24}), &layers);
    let page = Site::new(&look_at(&doc), Kind::Html);
    assert_eq!(page.rule(":root"), "--side: 24px");
    // It isn't as tall as the variable says.
    assert_eq!(page.rule(".it"), "width: var(--side); height: 10px");
    assert!(page.rule(".most").starts_with("max-width: var(--side); "));
}
