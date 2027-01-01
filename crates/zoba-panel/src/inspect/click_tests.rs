//
//  Zoba
//  click_tests.rs
//
//  Created by Ngonidzashe Mangudya on 02/01/2027.
//  Copyright (c) 2027 Codecraft Solutions.
//

use proptest::prelude::*;
use serde_json::{Value as Json, json};

use crate::{inspect::Did, testing::Table};

fn screen(id: &str, name: &str, x: i32, children: &Json) -> Json {
    json!({"id": id, "type": "frame", "name": name, "x": x, "w": 400, "h": 800, "children": children})
}

/// A list, a bill and a sheet, a switch in two variants, and a use of it.
fn app() -> Table {
    let button = |id: &str| json!({"id": id, "type": "rect", "w": 100, "h": 40});
    Table::new(&[
        screen(
            "list0001",
            "Bills",
            0,
            &json!([button("row00001"), button("row00002")]),
        ),
        screen("bill0001", "Bill", 500, &json!([button("pay00001")])),
        screen("paid0001", "Paid", 1000, &json!([button("done0001")])),
        json!({"id": "set00001", "type": "frame", "name": "Switch", "x": 1500, "w": 200, "h": 100,
            "variants": {"state": ["off", "on"]}, "children": [
            {"id": "off00001", "type": "frame", "component": true, "variant": {"state": "off"},
             "w": 40, "h": 20, "children": [button("knob0001")]},
            {"id": "on000001", "type": "frame", "component": true, "variant": {"state": "on"},
             "x": 60, "w": 40, "h": 20},
        ]}),
        json!({"id": "use00001", "type": "use", "of": "off00001", "x": 1800}),
    ])
}

fn go(table: &Table, id: &str) -> Json {
    table.keys(id)["go"].clone()
}

fn titles(table: &mut Table, words: &str) -> Vec<String> {
    let all = table.cell("go").offers(words);
    all.iter().map(|own| own.title.to_string()).collect()
}

#[test]
fn a_click_leads_to_a_screen() {
    let mut table = app();
    table.pick(&["row00001"]);
    assert_eq!(table.panel().section("click").unwrap().cells.len(), 2);
    // What it is in and components aren't offered.
    assert_eq!(
        titles(&mut table, ""),
        ["Go back", "Next screen", "Bill", "Paid", "Switch"]
    );
    assert_eq!(titles(&mut table, "pai"), ["Paid"]);
    assert!(table.typed("go", "bill0001"));
    assert_eq!(go(&table, "row00001"), "bill0001");
    assert!(table.answer("go.as", &Did::Chose(1)));
    assert!(table.answer("go.move", &Did::Chose(3)));
    assert_eq!(
        go(&table, "row00001"),
        json!({"to": "bill0001", "as": "over", "move": "up"})
    );
    // Another screen comes the way the first one did.
    assert!(table.typed("go", "paid"));
    assert_eq!(
        go(&table, "row00001"),
        json!({"to": "paid0001", "as": "over", "move": "up"})
    );
    assert!(table.answer("go.as", &Did::Chose(0)));
    assert!(table.typed("go", "next"));
    assert_eq!(go(&table, "row00001"), json!({"to": "next", "move": "up"}));
    assert!(table.panel().cell("go.as").is_none());
    assert!(table.typed("go", "back"));
    assert_eq!(go(&table, "row00001"), "back");
    assert!(table.panel().cell("go.move").is_none());
    assert!(table.typed("go", " "));
    assert_eq!(go(&table, "row00001"), Json::Null);
    assert!(!table.typed("go", "qqqqq"));
    assert!(!table.answer("go", &Did::Switched(true)));
}

#[test]
fn several_layers_can_lead_to_different_screens() {
    let mut table = app();
    table.pick(&["row00001"]);
    assert!(table.typed("go", "bill0001"));
    table.pick(&["row00002"]);
    assert!(table.typed("go", "paid0001"));
    table.pick(&["row00001", "row00002"]);
    assert!(table.cell("go").field().unwrap().is_mixed);
    assert!(table.answer("go.move", &Did::Chose(1)));
    assert_eq!(
        go(&table, "row00001"),
        json!({"to": "bill0001", "move": "fade"})
    );
    assert_eq!(
        go(&table, "row00002"),
        json!({"to": "paid0001", "move": "fade"})
    );
    assert!(!table.answer("go.move", &Did::Chose(9)));
    assert!(!table.answer("go.move", &Did::Removed));
}

#[test]
fn a_switch_shows_its_other_variant() {
    let mut table = app();
    for layer in ["use00001", "off00001", "knob0001"] {
        table.pick(&[layer]);
        assert!(
            titles(&mut table, "").contains(&"Show on".to_owned()),
            "{layer}"
        );
        assert!(table.typed("go", "Show on"), "{layer}");
        assert_eq!(
            go(&table, layer),
            json!({"show": {"state": "on"}}),
            "{layer}"
        );
        assert_eq!(&*table.cell("go").field().unwrap().text, "Show on");
    }
    // A part of the use as well.
    table.pick(&["use00001/knob0001"]);
    assert!(table.typed("go", "Show off"));
    assert_eq!(
        table.keys("use00001")["parts"],
        json!({"knob0001": {"go": {"show": {"state": "off"}}}})
    );
}

#[test]
fn says_when_a_screen_is_gone() {
    let mut table = app();
    table.pick(&["row00001"]);
    assert!(table.typed("go", "bill0001"));
    table.edit(|draft| {
        draft.remove(
            &zoba_doc::testing::path("bill0001"),
            zoba_doc::Users::Refuse,
        )
    });
    assert_eq!(
        &*table.cell("go").field().unwrap().text,
        "A screen that is gone"
    );
}

#[test]
fn bars_stay_while_a_screen_scrolls() {
    let mut table = app();
    table.pick(&["row00001"]);
    assert!(table.answer("stay", &Did::Switched(true)));
    assert_eq!(table.keys("row00001")["stay"], true);
    assert!(table.answer("stay", &Did::Switched(false)));
    assert_eq!(table.keys("row00001")["stay"], Json::Null);
    // A screen itself has nothing to stay in.
    table.pick(&["list0001"]);
    assert!(table.panel().cell("stay").is_none());
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 48,
        rng_seed: prop::test_runner::RngSeed::Fixed(0x000C_11C4),
        failure_persistence: None,
        ..ProptestConfig::default()
    })]

    /// Whatever somebody answers, the panel can be made again, and says the
    /// last thing they said.
    #[test]
    fn the_last_answer_counts(answers in prop::collection::vec((0..3_usize, 0..8_usize), 1..16)) {
        let mut table = app();
        table.pick(&["row00001"]);
        for (cell, at) in answers {
            match cell {
                0 => {
                    let offers = table.cell("go").offers("");
                    let offer = &offers[at % offers.len()];
                    prop_assert!(table.typed("go", &offer.words));
                    let now = table.cell("go");
                    prop_assert_eq!(&now.field().unwrap().text, &offer.title);
                }
                own => {
                    let (id, most) = [("go.as", 2), ("go.move", 4)][own - 1];
                    if table.panel().cell(id).is_none() {
                        continue;
                    }
                    prop_assert!(table.answer(id, &Did::Chose(at % most)));
                    let crate::inspect::Shows::Pick { now, .. } = table.cell(id).shows else {
                        panic!("it is no pick");
                    };
                    prop_assert_eq!(now, Some(at % most));
                }
            }
        }
    }
}
