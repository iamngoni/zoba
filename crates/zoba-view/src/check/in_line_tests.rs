//
//  Zoba
//  in_line_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for finding what is nearly in line.

use serde_json::{Value as Json, json};

use super::*;
use crate::testing::wrong;

fn tiles(places: &[(f64, f64, f64, f64)]) -> Vec<String> {
    let tiles: Vec<Json> = places
        .iter()
        .enumerate()
        .map(|(at, (x, y, w, h))| {
            json!({"id": format!("aaaaaab{at}"), "type": "rect", "name": format!("Tile {at}"),
                   "x": x, "y": y, "w": w, "h": h, "fill": "#17231F"})
        })
        .collect();
    wrong(&[
        json!({"id": "aaaaaaa1", "type": "frame", "w": 900, "h": 900, "fill": "#FFFFFF",
                   "children": tiles}),
    ])
}

#[test]
fn one_that_is_a_little_off_is_found() {
    let found = tiles(&[
        (24.0, 0.0, 80.0, 40.0),
        (24.0, 60.0, 100.0, 40.0),
        (25.5, 120.0, 130.0, 40.0),
    ]);
    assert_eq!(
        found,
        ["\"Tile 2\" (`aaaaaab2`): its left side is 25.5, and that of 2 beside it is 24"]
    );
}

#[test]
fn those_in_line_in_another_way_are_fine() {
    // Its left side is off, but its middle isn't.
    let found = tiles(&[
        (24.0, 0.0, 100.0, 40.0),
        (24.0, 60.0, 100.0, 40.0),
        (25.0, 120.0, 98.0, 40.0),
    ]);
    assert!(found.is_empty(), "{found:?}");
    // Two don't agree on anything, and far off is on purpose.
    assert!(tiles(&[(24.0, 0.0, 80.0, 40.0), (25.0, 60.0, 90.0, 40.0)]).is_empty());
    let apart = [
        (24.0, 0.0, 80.0, 40.0),
        (24.0, 60.0, 100.0, 40.0),
        (40.0, 120.0, 130.0, 40.0),
    ];
    assert!(tiles(&apart).is_empty());
}

#[test]
fn text_is_only_judged_by_where_it_starts() {
    let text = |id: &str, x: f64, y: f64, words: &str| json!({"id": id, "type": "text", "name": words, "x": x, "y": y, "text": words});
    let card = |last: f64| {
        json!({"id": "aaaaaaa1", "type": "frame", "w": 300, "h": 200, "fill": "#FFFFFF",
               "children": [text("aaaaaaa2", 20.0, 10.0, "Rent"),
                            text("aaaaaaa3", 20.0, 50.0, "Groceries"),
                            text("aaaaaaa4", last, 90.0, "Car")]})
    };
    let found = wrong(&[card(22.0)]);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        found[0].contains("\"Car\"") && found[0].contains("left side is 22"),
        "{found:?}"
    );
    assert!(wrong(&[card(20.0)]).is_empty());
}

#[test]
fn many_that_agree_win() {
    let rect = |x| Rect::new(x, 0.0, 10.0, 10.0);
    let all = [1.0, 0.0, 0.0, 0.0, 2.0, 2.0].map(rect);
    assert_eq!(
        compare(0, &all, |rect| rect.x),
        Near::Off {
            at: 1.0,
            others: 0.0,
            count: 3
        }
    );
    assert_eq!(compare(1, &all, |rect| rect.x), Near::Same);
    let lonely = [1.0, 50.0, 90.0].map(rect);
    assert_eq!(compare(0, &lonely, |rect| rect.x), Near::Nothing);
}
