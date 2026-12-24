//
//  Zoba
//  select_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for going from one selection to another.

use serde_json::json;

use crate::{Act, testing::Table};

fn table() -> Table {
    Table::new(&[
        json!({"id": "two00001", "type": "frame", "name": "Two", "x": 500, "y": 10, "w": 400, "h": 300, "children": [
            {"id": "free0002", "type": "rect", "x": 100, "y": 0, "w": 50, "h": 50, "fill": "#FF0000"},
            {"id": "free0001", "type": "rect", "x": 0, "y": 5, "w": 50, "h": 50, "fill": "#FF0000"},
            {"id": "free0003", "type": "rect", "x": 0, "y": 100, "w": 50, "h": 50, "fill": "#00FF00"},
            {"id": "lock0001", "type": "rect", "x": 0, "y": 200, "w": 50, "h": 50, "fill": "#FF0000", "locked": true},
        ]}),
        json!({"id": "one00001", "type": "frame", "name": "One", "w": 400, "h": 300, "layout": "row", "children": [
            {"id": "row00001", "type": "text", "text": "a", "size": 20},
            {"id": "row00002", "type": "text", "text": "b", "size": 20, "weight": 700},
            {"id": "row00003", "type": "text", "text": "c", "size": 20},
        ]}),
        json!({"id": "loose001", "type": "ellipse", "x": 0, "y": 600, "w": 50, "h": 50}),
    ])
}

fn picks(table: &mut Table, act: Act) -> Vec<String> {
    table.hand.act(act);
    table.take_in();
    table.picked()
}

#[test]
fn everything_beside_what_is_selected() {
    let mut table = table();
    let all = ["one00001", "two00001", "loose001"];
    assert_eq!(picks(&mut table, Act::SelectAll), all, "as one reads them");
    table.pick(&["free0003"]);
    let own = ["free0001", "free0002", "free0003"];
    assert_eq!(picks(&mut table, Act::SelectAll), own);
    table.pick(&["free0003"]);
    assert_eq!(picks(&mut table, Act::SelectRest), ["free0001", "free0002"]);
    table.pick(&["free0003", "row00002"]);
    assert_eq!(picks(&mut table, Act::SelectAll).len(), 6);
}

#[test]
fn further_in_and_out_again() {
    let mut table = table();
    table.pick(&["one00001"]);
    let rows = ["row00001", "row00002", "row00003"];
    assert_eq!(picks(&mut table, Act::SelectInside), rows);
    assert_eq!(picks(&mut table, Act::SelectAround), ["one00001"]);
    assert_eq!(picks(&mut table, Act::SelectAround), ["one00001"]);
    assert!(!table.hand.can(Act::SelectAround));
    table.pick(&["row00001"]);
    picks(&mut table, Act::SelectInside);
    assert!(table.hand.is_typing(), "in a text there are only words");
    assert_eq!(picks(&mut table, Act::SelectAround), ["one00001"]);
    assert!(!table.hand.is_typing());
    table.pick(&["loose001"]);
    assert_eq!(picks(&mut table, Act::SelectInside), ["loose001"]);
}

#[test]
fn the_next_and_the_one_before() {
    let mut table = table();
    assert_eq!(picks(&mut table, Act::SelectNext), ["one00001"]);
    assert_eq!(picks(&mut table, Act::SelectNext), ["two00001"]);
    assert_eq!(picks(&mut table, Act::SelectNext), ["loose001"]);
    assert_eq!(picks(&mut table, Act::SelectNext), ["one00001"]);
    assert_eq!(picks(&mut table, Act::SelectPrevious), ["loose001"]);
    table.pick(&["row00002"]);
    assert_eq!(picks(&mut table, Act::SelectNext), ["row00003"]);
    table.pick(&[]);
    assert_eq!(picks(&mut table, Act::SelectPrevious), ["loose001"]);
    let seen = table.hand.camera().seen((1000.0, 800.0));
    assert!(seen.holds(20.0, 620.0), "it comes into view");
}

#[test]
fn everything_that_looks_the_same() {
    let mut table = table();
    table.pick(&["free0001"]);
    assert_eq!(
        picks(&mut table, Act::SameFill),
        ["free0002", "free0001"],
        "without what is locked"
    );
    table.pick(&["row00001", "free0001"]);
    assert_eq!(
        picks(&mut table, Act::SameText),
        ["row00001", "row00003", "free0001"]
    );
    table.pick(&["loose001"]);
    assert_eq!(picks(&mut table, Act::SameFill), ["loose001"]);
    assert_eq!(picks(&mut table, Act::SameBorder), ["loose001"]);
    assert_eq!(picks(&mut table, Act::SameEffects), ["loose001"]);
}

#[test]
fn from_screen_to_screen() {
    let mut table = table();
    assert_eq!(picks(&mut table, Act::NextScreen), ["one00001"]);
    let seen = |table: &Table| table.hand.camera().seen((1000.0, 800.0));
    assert!(seen(&table).holds(200.0, 150.0));
    assert_eq!(picks(&mut table, Act::NextScreen), ["two00001"]);
    assert_eq!(picks(&mut table, Act::NextScreen), ["one00001"]);
    assert_eq!(picks(&mut table, Act::PreviousScreen), ["two00001"]);
    let mut empty = Table::new(&[]);
    assert!(picks(&mut empty, Act::NextScreen).is_empty());
    assert!(picks(&mut empty, Act::SelectNext).is_empty());
}

#[test]
fn from_a_use_to_its_component() {
    let mut table = Table::new(&[
        json!({"id": "chip0001", "type": "frame", "name": "Chip", "component": true, "w": 40, "h": 20}),
        json!({"id": "use00001", "type": "use", "of": "chip0001", "x": 100}),
        json!({"id": "use00002", "type": "use", "of": "chip0001", "x": 200}),
    ]);
    table.pick(&["use00001"]);
    assert!(table.hand.can(Act::GoToComponent));
    assert_eq!(
        picks(&mut table, Act::SameComponent),
        ["use00001", "use00002"]
    );
    assert_eq!(picks(&mut table, Act::GoToComponent), ["chip0001"]);
    assert!(!table.hand.can(Act::GoToComponent));
    assert_eq!(picks(&mut table, Act::GoToComponent), ["chip0001"]);
}
