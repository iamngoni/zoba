//
//  Zoba
//  arrows_tests.rs
//
//  Created by Ngonidzashe Mangudya on 02/01/2027.
//  Copyright (c) 2027 Codecraft Solutions.
//

use proptest::{prelude::*, test_runner::RngSeed};
use serde_json::{Value as Json, json};

use super::*;
use crate::testing::Table;

fn app() -> Table {
    let screen = |id: &str, x: i32, go: Json| {
        json!({"id": id, "type": "frame", "x": x, "w": 100, "h": 200, "children": [
            {"id": format!("b{}", &id[1..]), "type": "rect", "x": 10, "y": 10, "w": 50, "h": 20, "go": go},
            {"id": format!("c{}", &id[1..]), "type": "rect", "x": 10, "y": 60, "w": 50, "h": 20},
        ]})
    };
    Table::new(&[
        screen("aone0001", 0, json!("atwo0001")),
        screen("atwo0001", 300, json!("aone0001")),
        screen("asix0001", 600, json!("back")),
    ])
}

fn arrows(table: &Table) -> Vec<(f64, f64)> {
    let all = table.hand.linked(table.hand.view());
    all.iter().map(|(from, to)| (from.x, to.x)).collect()
}

#[test]
fn what_is_selected_shows_where_it_leads_and_what_leads_to_it() {
    let mut table = app();
    assert_eq!(arrows(&table), []);
    table.pick(&["bone0001"]);
    assert_eq!(arrows(&table), [(10.0, 300.0)]);
    table.pick(&["cone0001"]);
    assert_eq!(arrows(&table), []);
    table.pick(&["aone0001"]);
    assert_eq!(arrows(&table), [(10.0, 300.0), (310.0, 0.0)]);
    table.pick(&["asix0001"]);
    assert_eq!(arrows(&table), []);
}

#[test]
fn a_part_of_a_use_has_an_arrow_of_its_own() {
    let mut table = Table::new(&[
        json!({"id": "tabs0001", "type": "component", "x": 600, "w": 100, "h": 40, "children": [
            {"id": "tab00001", "type": "rect", "x": 0, "y": 0, "w": 40, "h": 40, "go": "home0001"},
            {"id": "tab00002", "type": "rect", "x": 60, "y": 0, "w": 40, "h": 40, "go": "bill0001"},
        ]}),
        json!({"id": "home0001", "type": "frame", "w": 100, "h": 200, "children": [
            {"id": "use00001", "type": "use", "x": 0, "y": 150, "of": "tabs0001"},
        ]}),
        json!({"id": "bill0001", "type": "frame", "x": 300, "w": 100, "h": 200}),
    ]);
    table.pick(&["use00001/tab00002"]);
    assert_eq!(arrows(&table), [(60.0, 300.0)]);
    table.pick(&["use00001"]);
    assert_eq!(arrows(&table), [(0.0, 0.0), (60.0, 300.0)]);
}

#[test]
fn they_start_beside_what_is_clicked() {
    let from = Rect::new(0.0, 0.0, 50.0, 20.0);
    let arrow = Arrow::between(&from, &Rect::new(300.0, 0.0, 100.0, 200.0));
    assert_eq!((arrow.from, arrow.to), ((50.0, 10.0), (300.0, 40.0)));
    assert!(arrow.head().iter().all(|at| at.0 < 300.0));
    let arrow = Arrow::between(&from, &Rect::new(-300.0, 0.0, 100.0, 20.0));
    assert_eq!((arrow.from, arrow.to), ((0.0, 10.0), (-200.0, 10.0)));
    let arrow = Arrow::between(&from, &Rect::new(0.0, 300.0, 100.0, 200.0));
    assert_eq!((arrow.from, arrow.to), ((50.0, 10.0), (100.0, 340.0)));
    assert!(arrow.head().iter().all(|at| at.0 > 100.0));
}

fn boxes() -> impl Strategy<Value = Rect> {
    let far = -2000.0..2000.0;
    (far.clone(), far, 1.0..900.0, 1.0..900.0).prop_map(|(x, y, w, h)| Rect::new(x, y, w, h))
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 256,
        rng_seed: RngSeed::Fixed(61),
        failure_persistence: None,
        ..ProptestConfig::default()
    })]

    /// An arrow goes from the edge of one box to the edge of the other, and
    /// comes to that from outside.
    #[test]
    fn they_go_from_edge_to_edge(from in boxes(), to in boxes()) {
        let arrow = Arrow::between(&from, &to);
        let is_on_edge = |own: &Rect, (x, y): (f64, f64)| {
            (x == own.x || x == own.right()) && y >= own.y && y <= own.bottom()
        };
        prop_assert!(is_on_edge(&from, arrow.from));
        prop_assert!(is_on_edge(&to, arrow.to));
        let is_outside = if arrow.to.0 == to.x { arrow.bends[1].0 < to.x } else { arrow.bends[1].0 > to.right() };
        prop_assert!(is_outside);
    }
}
