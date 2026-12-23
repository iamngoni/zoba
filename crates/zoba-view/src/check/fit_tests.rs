//
//  Zoba
//  fit_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for whether things fit.

use serde_json::{Value as Json, json};

use crate::testing::{screen, wrong};

fn row(id: &str, more: &Json, children: &Json) -> Json {
    let mut row = json!({
        "id": id, "type": "frame", "name": "Row", "layout": "row", "w": 100, "h": 40,
        "children": children,
    });
    let row_keys = row.as_object_mut().unwrap();
    row_keys.extend(more.as_object().unwrap().clone());
    row
}

fn tile(id: &str, w: f64) -> Json {
    json!({"id": id, "type": "rect", "w": w, "h": 20, "fill": "#17231F"})
}

#[test]
fn a_row_with_too_much_in_it_is_found() {
    let full = json!([tile("aaaaaaa2", 60.0), tile("aaaaaaa3", 60.0)]);
    let found = wrong(&[row("aaaaaaa1", &json!({}), &full)]);
    assert_eq!(
        found,
        [
            "\"Row\" (`aaaaaaa1`): what is in it needs 120 across, and there is room for 100. It \
          sticks out on the right"
        ]
    );
    // It may scroll.
    let found = wrong(&[row("aaaaaaa1", &json!({"clip": true}), &full)]);
    assert!(found[0].contains("cut off on the right, which is fine if it scrolls"));
    // And a screen around it may cut it off too.
    let around = json!({
        "id": "aaaaaaa0", "type": "frame", "w": 105, "h": 60, "clip": true,
        "children": [row("aaaaaaa1", &json!({}), &full)],
    });
    let found = wrong(&[around]);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].contains("which is fine if it scrolls"));
    // It fits, but the space around it is gone.
    let found = wrong(&[row(
        "aaaaaaa1",
        &json!({"padding": 10}),
        &json!([tile("aaaaaaa2", 85.0)]),
    )]);
    assert!(
        found[0].contains("5 of its padding on the right is used up"),
        "{found:?}"
    );
}

/// What is said about a row that is wider than the screen it is in.
fn in_a_screen(around: &Json, row_more: &Json) -> String {
    let full = json!([tile("aaaaaaa2", 200.0), tile("aaaaaaa3", 200.0)]);
    let mut card = json!({
        "id": "aaaaaaa4", "type": "frame", "name": "Card", "x": 20, "y": 20, "w": 260, "h": 80,
        "children": [row("aaaaaaa1", &json!({"w": 240}), &full)],
    });
    let keys = card.as_object_mut().unwrap();
    keys.extend(around.as_object().unwrap().clone());
    let inner = card["children"][0].as_object_mut().unwrap();
    inner.extend(row_more.as_object().unwrap().clone());
    let found = wrong(&[json!({
        "id": "aaaaaaa0", "type": "frame", "name": "Home", "w": 300, "h": 200, "clip": true,
        "fill": "#F4F6F5", "children": [card],
    })]);
    assert_eq!(found.len(), 1, "{found:?}");
    found[0].clone()
}

#[test]
fn a_row_that_scrolls_is_not_a_card_that_is_too_small() {
    let scrolls = |text: &str| text.contains("which is fine if it scrolls");
    let sticks_out = |text: &str| text.contains("It sticks out on the right");
    let none = json!({});
    // Nobody sees where a row without paint ends, only where the screen does.
    assert!(scrolls(&in_a_screen(&none, &none)));
    let white = json!({"fill": "#FFFFFF"});
    assert!(sticks_out(&in_a_screen(&none, &white)));
    // The card around it has an edge that everybody sees.
    assert!(sticks_out(&in_a_screen(&white, &none)));
    let line = json!({"stroke": {"paint": "#D0D9D3", "width": 1}});
    assert!(sticks_out(&in_a_screen(&line, &none)));
    // In the colour of the screen there is nothing to see.
    let same = json!({"fill": "#F4F6F5"});
    assert!(scrolls(&in_a_screen(&same, &none)));
    // Neither does a line below it show how wide it is.
    let below = json!({"stroke": {"paint": "#D0D9D3", "width": [0, 0, 1, 0]}});
    assert!(scrolls(&in_a_screen(&below, &none)));
    // A bar as wide as the screen ends where the screen does.
    let wide = json!({"fill": "#FFFFFF", "x": 0, "w": 300});
    assert!(scrolls(&in_a_screen(&wide, &none)));
    // What the card cuts off by itself may scroll in it.
    let clips = json!({"fill": "#FFFFFF", "clip": true});
    assert!(scrolls(&in_a_screen(&clips, &none)));
}

#[test]
fn what_fits_is_not_mentioned() {
    let fine = json!([tile("aaaaaaa2", 50.0), tile("aaaaaaa3", 50.0)]);
    assert!(wrong(&[row("aaaaaaa1", &json!({}), &fine)]).is_empty());
    // One that sticks out by hand is a badge or an ornament.
    let badge = json!([tile("aaaaaaa2", 50.0),
        {"id": "aaaaaaa3", "type": "rect", "place": "free", "x": 90, "y": -10, "w": 20, "h": 20,
         "fill": "#C0392B"}]);
    assert!(wrong(&[row("aaaaaaa1", &json!({}), &badge)]).is_empty());
}

#[test]
fn rows_with_one_name_are_told_together() {
    let full = |a: &str, b: &str| json!([tile(a, 60.0), tile(b, 70.0)]);
    let found = wrong(&[
        row("aaaaaaa1", &json!({"x": 0}), &full("aaaaaab1", "aaaaaab2")),
        row(
            "aaaaaaa2",
            &json!({"x": 200}),
            &full("aaaaaab3", "aaaaaab4"),
        ),
        row(
            "aaaaaaa3",
            &json!({"x": 400}),
            &full("aaaaaab5", "aaaaaab6"),
        ),
    ]);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].starts_with("\"Row\" (`aaaaaaa1`) and 2 others: "));
}

#[test]
fn something_without_a_size_is_found() {
    let found = wrong(&[
        json!({"id": "aaaaaaa1", "type": "rect", "name": "Card", "w": 80, "fill": "#17231F"}),
        // A line has a border, and one thing may be flat on purpose.
        json!({"id": "aaaaaaa2", "type": "rect", "w": 80, "h": 0, "stroke": "#17231F"}),
        json!({"id": "aaaaaaa3", "type": "rect", "w": 80, "h": 0, "fill": "#17231F"}),
        // Nobody misses an empty frame.
        json!({"id": "aaaaaaa4", "type": "frame"}),
    ]);
    assert_eq!(
        found,
        ["\"Card\" (`aaaaaaa1`): it is 80 × 0, so it can't be seen. Give it a width and a height"]
    );
    let squeezed = json!([tile("aaaaaaa2", 100.0),
        {"id": "aaaaaaa3", "type": "rect", "name": "Rest", "w": "fill", "h": 20, "fill": "#17231F"}]);
    let found = wrong(&[row("aaaaaaa1", &json!({}), &squeezed)]);
    assert!(found[0].contains("\"Rest\"") && found[0].contains("leave no room for it"));
}

#[test]
fn a_layer_outside_its_frame_is_found() {
    let frame = |clip| {
        json!({"id": "aaaaaaa1", "type": "frame", "name": "Card", "w": 100, "h": 100, "clip": clip,
               "children": [{"id": "aaaaaaa2", "type": "rect", "name": "Dot", "x": 120, "y": 10,
                             "w": 20, "h": 20, "fill": "#17231F"}]})
    };
    let found = wrong(&[frame(true)]);
    assert_eq!(found.len(), 1);
    assert!(
        found[0].contains("outside \"Card\" (`aaaaaaa1`), which cuts it off"),
        "{found:?}"
    );
    assert!(wrong(&[frame(false)]).is_empty());
}

#[test]
fn screens_on_top_of_each_other_are_found() {
    let found = wrong(&[screen("screen01", 0.0), screen("screen02", 150.0)]);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].contains("(`screen02`): it overlaps \"Home\" (`screen01`) by 50 × 300"));
    assert!(wrong(&[screen("screen01", 0.0), screen("screen02", 200.0)]).is_empty());
    // A board with screens on it.
    let board = json!({"id": "boardddd", "type": "frame", "x": -50, "y": -50, "w": 900, "h": 500,
                       "fill": "#FFFFFF"});
    assert!(wrong(&[board, screen("screen01", 0.0)]).is_empty());
}
