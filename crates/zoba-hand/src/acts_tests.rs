//
//  Zoba
//  acts_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for the list of actions, and for those that need no file of their
//! own.

use std::collections::HashSet;

use serde_json::json;

use super::*;
use crate::testing::Table;

fn table() -> Table {
    Table::new(&[
        json!({"id": "screen01", "type": "frame", "name": "Home", "w": 400, "h": 300, "fill": "#FFFFFF", "children": [
            {"id": "title001", "type": "text", "text": "Rent", "x": 20, "y": 20},
            {"id": "card0001", "type": "frame", "name": "Card", "x": 30, "y": 60, "w": 200, "h": 100, "fill": "#EEEEEE", "children": [
                {"id": "dot00001", "type": "ellipse", "x": 10, "y": 10, "w": 20, "h": 20, "fill": "#FF0000"},
            ]},
        ]}),
        json!({"id": "loose001", "type": "rect", "x": 600, "y": 0, "w": 50, "h": 50, "fill": "#00FF00"}),
    ])
}

#[test]
fn no_two_actions_share_a_key_or_a_name() {
    let mut keys = HashSet::new();
    let mut titles = HashSet::new();
    for act in Act::ALL {
        assert!(titles.insert(act.title()), "{act:?}");
        assert!(!act.words().is_empty(), "{act:?} can't be found");
        for key in act.keys() {
            assert!(keys.insert(*key), "{key} does two things");
        }
    }
    let menus: HashSet<Menu> = Act::ALL.iter().map(|act| act.menu()).collect();
    assert_eq!(menus.len(), 7);
}

#[test]
fn an_action_that_can_be_done_never_does_nothing() {
    // Those that only look at something else, or that find nothing here.
    let quiet = |act: Act| {
        matches!(
            act.menu(),
            Menu::Select | Menu::View | Menu::Reuse | Menu::Text
        ) || matches!(act, Act::Forward | Act::Front | Act::Backward | Act::Back)
    };
    for act in Act::ALL.iter().copied().filter(|act| !quiet(*act)) {
        for picked in [&["card0001"][..], &["title001", "card0001"], &["loose001"]] {
            let mut table = table();
            table.pick(picked);
            let can = table.hand.can(act);
            table.hand.act(act);
            table.take_in();
            assert_eq!(
                can,
                !table.made.is_empty(),
                "{act:?} with {picked:?}: {:?} {:?}",
                table.made,
                table.refused
            );
            table.doc.check().unwrap();
        }
    }
}

#[test]
fn with_nothing_selected_nothing_is_changed() {
    for act in Act::ALL {
        let mut table = table();
        table.hand.act(*act);
        table.take_in();
        assert!(table.made.is_empty(), "{act:?} made {:?}", table.made);
    }
}

#[test]
fn deleting_takes_layers_out() {
    let mut table = table();
    table.pick(&["card0001", "dot00001"]);
    table.hand.act(Act::Remove);
    table.take_in();
    assert_eq!(table.made, ["Deleted Card"]);
    assert_eq!(table.doc_order("screen01"), ["title001"]);
    assert!(table.picked().is_empty());
}

#[test]
fn deleting_a_component_leaves_its_uses_as_they_look() {
    let mut table = Table::new(&[
        json!({"id": "chip0001", "type": "frame", "name": "Chip", "component": true, "w": 40, "h": 20, "fill": "#112233"}),
        json!({"id": "use00001", "type": "use", "of": "chip0001", "x": 100}),
        json!({"id": "use00002", "type": "use", "of": "chip0001", "x": 200}),
    ]);
    table.pick(&["chip0001", "use00002"]);
    table.hand.act(Act::Remove);
    table.take_in();
    assert_eq!(table.told, ["1 use of it is plain layers now"]);
    let left = table.keys("use00001");
    assert_eq!(left["type"], "frame");
    assert_eq!(left["fill"], "#112233");
}

#[test]
fn hiding_and_locking_take_turns() {
    let mut table = table();
    table.pick(&["title001", "card0001"]);
    assert_eq!(table.hand.title(Act::Hide), "Hide");
    table.hand.act(Act::Hide);
    table.take_in();
    assert_eq!(table.keys("card0001")["hidden"], true);
    assert_eq!(table.hand.title(Act::Hide), "Show");
    assert_eq!(
        table.picked(),
        ["title001", "card0001"],
        "it can be shown again"
    );
    table.hand.act(Act::Hide);
    table.take_in();
    assert!(table.keys("card0001").get("hidden").is_none());
    table.pick(&["card0001"]);
    table.hand.act(Act::Lock);
    table.take_in();
    assert_eq!(table.hand.title(Act::Lock), "Unlock");
    assert_eq!(
        table.made,
        ["Hid 2 layers", "Showed 2 layers", "Locked Card"]
    );
}

#[test]
fn a_locked_or_hidden_layer_can_still_be_deleted() {
    let mut table = Table::new(&[
        json!({"id": "hid00001", "type": "rect", "w": 10, "h": 10, "hidden": true}),
        json!({"id": "hold0001", "type": "frame", "w": 10, "h": 10, "hidden": true, "children": [
            {"id": "in000001", "type": "rect", "w": 10, "h": 10},
        ]}),
    ]);
    table.pick(&["hid00001", "hold0001", "in000001"]);
    table.hand.act(Act::Remove);
    table.take_in();
    assert!(table.refused.is_empty(), "{:?}", table.refused);
    assert_eq!(table.doc.layer_count(), 0);
}

#[test]
fn what_is_shown_over_the_design_is_switched() {
    let mut table = table();
    let before = table.hand.extras();
    for act in [Act::Rulers, Act::Guides, Act::UnitLines, Act::Comments] {
        table.hand.act(act);
    }
    let after = table.hand.extras();
    assert_ne!(before.rulers, after.rulers);
    assert_ne!(before.guides, after.guides);
    assert_ne!(before.units, after.units);
    assert_ne!(before.comments, after.comments);
}

#[test]
fn zooming_keeps_the_middle() {
    let mut table = table();
    table.hand.act(Act::ShowAll);
    let middle = (500.0, 400.0);
    let before = table.hand.camera().page(middle);
    table.hand.act(Act::ZoomIn);
    let close = table.hand.camera();
    assert!((close.page(middle).0 - before.0).abs() < 1e-6);
    table.hand.act(Act::ZoomOut);
    table.hand.act(Act::ZoomActual);
    assert!((table.hand.camera().zoom - 1.0).abs() < 1e-9);
    table.pick(&["dot00001"]);
    table.hand.act(Act::ShowPicked);
    let seen = table.hand.camera().seen((1000.0, 800.0));
    assert!(seen.holds(50.0, 80.0));
}
