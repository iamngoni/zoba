//
//  Zoba
//  spacing_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for changing gaps and padding on the canvas.

use proptest::{prelude::*, test_runner::RngSeed};
use serde_json::{Value as Json, json};
use zoba_doc::testing::path;

use super::*;
use crate::{Tool, testing::Table};

const NONE: Keys = Keys {
    shift: false,
    alt: false,
    command: false,
    control: false,
    space: false,
};
const SHIFT: Keys = Keys {
    shift: true,
    ..NONE
};
const ALT: Keys = Keys { alt: true, ..NONE };
const BOTH: Keys = Keys { alt: true, ..SHIFT };

fn boxed(id: &str) -> Json {
    json!({"id": id, "type": "rect", "w": 80, "h": 60, "fill": "#D8D4C8"})
}

/// A row of 300 by 160 at 100, 60, with a gap of 20 from 196 to 216.
fn row(more: &Json) -> Json {
    let mut own = json!({"id": "bills000", "type": "row", "x": 100, "y": 60, "w": 300, "h": 160,
        "gap": 20, "padding": 16, "fill": "#FFFFFF", "children": [boxed("one00000"), boxed("two00000")]});
    let map = own.as_object_mut().unwrap();
    map.extend(more.as_object().unwrap().clone());
    own
}

fn table(more: &Json) -> Table {
    let mut table = Table::new(&[row(more)]);
    table.pick(&["bills000"]);
    table.hand.point((300.0, 200.0), NONE);
    table
}

/// Where the handle of a space is.
fn bar(table: &Table, kind: SpaceKind) -> Place {
    let bars = table.hand.bars();
    let own = bars.iter().find(|bar| bar.kind == kind);
    own.unwrap_or_else(|| panic!("{kind:?} of {bars:?}"))
        .middle()
}

/// Drags the handle of a space, and says what a key of the layer is then.
fn pull(table: &mut Table, kind: SpaceKind, by: (f64, f64), keys: Keys, key: &str) -> Json {
    table.hand.point((300.0, 200.0), keys);
    let (x, y) = bar(table, kind);
    table.drag_with((x, y), (x + by.0, y + by.1), keys);
    let keys = table.keys("bills000");
    keys.get(key).cloned().unwrap_or_default()
}

#[test]
fn a_gap_follows_the_pointer() {
    let mut table = table(&json!({}));
    assert_eq!(bar(&table, SpaceKind::Columns), (206.0, 140.0));
    assert_eq!(
        pull(&mut table, SpaceKind::Columns, (25.4, 9.0), NONE, "gap"),
        json!(45)
    );
    assert_eq!(table.at("two00000"), (241.0, 76.0));
    assert_eq!(table.made, ["Changed the gap of a frame"]);
    assert_eq!(
        pull(&mut table, SpaceKind::Columns, (-12.0, 0.0), SHIFT, "gap"),
        json!(30)
    );
    assert_eq!(
        pull(&mut table, SpaceKind::Columns, (-90.0, 0.0), NONE, "gap"),
        Json::Null,
        "nothing is written"
    );
    assert_eq!(table.at("two00000"), (196.0, 76.0));
    assert_eq!(table.picked(), ["bills000"]);
}

#[test]
fn padding_grows_towards_the_middle() {
    let mut table = table(&json!({}));
    let mut pull = |kind, by, keys| pull(&mut table, kind, by, keys, "padding");
    assert_eq!(
        pull(SpaceKind::Top, (0.0, 4.0), NONE),
        json!([20, 16, 16, 16])
    );
    assert_eq!(
        pull(SpaceKind::Bottom, (0.0, 4.0), NONE),
        json!([20, 16, 12, 16])
    );
    assert_eq!(
        pull(SpaceKind::Left, (8.0, 0.0), NONE),
        json!([20, 16, 12, 24])
    );
    assert_eq!(
        pull(SpaceKind::Right, (-8.0, 0.0), ALT),
        json!([20, 24, 12, 24])
    );
    assert_eq!(pull(SpaceKind::Top, (0.0, -8.0), BOTH), json!(12));
    assert_eq!(
        pull(SpaceKind::Top, (0.0, 12.0), SHIFT),
        json!([20, 12, 12, 12])
    );
    assert_eq!(table.made.last().unwrap(), "Changed the padding of a frame");
}

#[test]
fn what_follows_a_variable_still_does_on_the_other_sides() {
    let mut table = table(&json!({"padding": ["$space", 16], "gap": "$space"}));
    table.edit(|draft| draft.set_vars(json!({"space": 24}).as_object().unwrap()));
    let padding = pull(&mut table, SpaceKind::Top, (0.0, 5.0), NONE, "padding");
    assert_eq!(padding, json!([29, 16, "$space", 16]));
    assert_eq!(
        pull(&mut table, SpaceKind::Columns, (6.0, 0.0), NONE, "gap"),
        json!(30)
    );
}

#[test]
fn lines_have_a_gap_of_their_own() {
    let mut table = table(&json!({"wrap": true, "w": 180}));
    table.hand.point((150.0, 100.0), NONE);
    let (x, y) = bar(&table, SpaceKind::Rows);
    assert_eq!((x, y), (190.0, 146.0));
    table.drag((x, y), (x, y + 10.0));
    assert_eq!(table.keys("bills000")["gap"], json!([30, 20]));
    table.hand.point((150.0, 100.0), ALT);
    let (x, y) = bar(&table, SpaceKind::Rows);
    table.drag_with((x, y), (x, y - 26.0), ALT);
    assert_eq!(table.keys("bills000")["gap"], json!(4), "both");
}

#[test]
fn a_column_and_a_grid_have_handles_too() {
    let mut table = table(&json!({"layout": "column", "h": 200}));
    assert_eq!(bar(&table, SpaceKind::Rows), (250.0, 146.0));
    assert_eq!(
        pull(&mut table, SpaceKind::Rows, (0.0, 10.0), NONE, "gap"),
        json!(30)
    );

    let mut table = self::table(&json!({"layout": "grid", "columns": 2}));
    assert_eq!(
        bar(&table, SpaceKind::Columns),
        (250.0, 106.0),
        "along what is in it"
    );
    assert_eq!(
        pull(&mut table, SpaceKind::Columns, (10.0, 0.0), NONE, "gap"),
        json!([20, 30])
    );
}

#[test]
fn a_use_gets_spaces_of_its_own() {
    let mut own = row(&json!({"component": true}));
    own["x"] = json!(600);
    let mut table = Table::new(&[
        own,
        json!({"id": "uses0000", "type": "use", "of": "bills000", "x": 100, "y": 60}),
    ]);
    table.pick(&["uses0000"]);
    table.hand.point((300.0, 200.0), NONE);
    let (x, y) = bar(&table, SpaceKind::Columns);
    table.drag((x, y), (x + 10.0, y));
    assert_eq!(table.keys("uses0000")["gap"], json!(30));
    assert_eq!(table.keys("bills000")["gap"], json!(20));
}

#[test]
fn there_are_only_handles_when_they_are_of_use() {
    let count = |table: &Table| table.hand.bars().len();
    let mut own = table(&json!({}));
    assert_eq!(count(&own), 5);
    own.hand.point((50.0, 50.0), NONE);
    assert_eq!(count(&own), 0, "the pointer is elsewhere");
    own.hand.point((300.0, 200.0), NONE);
    own.zoom(0.4);
    assert_eq!(count(&own), 0, "too small");
    own.zoom(2.5);
    own.hand.take(Tool::Pen);
    assert_eq!(count(&own), 0);
    own.hand.take(Tool::Move);
    own.pick(&["bills000", "one00000"]);
    assert_eq!(count(&own), 0);
    own.pick(&["one00000"]);
    assert_eq!(count(&own), 0, "it has no layout");
    for (more, wanted) in [
        (json!({"locked": true}), 0),
        (json!({"layout": "free"}), 0),
        (json!({"justify": "between"}), 4),
        (json!({"children": []}), 4),
    ] {
        assert_eq!(count(&table(&more)), wanted, "{more}");
    }
}

#[test]
fn a_click_on_a_handle_changes_nothing() {
    let mut table = table(&json!({}));
    let at = bar(&table, SpaceKind::Columns);
    table.click(at);
    assert!(table.made.is_empty());
    assert_eq!(table.picked(), ["bills000"]);
    // What is under the pointer isn't pointed at there.
    table.hand.point((206.0, 140.0), NONE);
    assert_eq!(table.hand.hovered(), None);
    // Given up, it is as it was.
    table.start(at, (260.0, 140.0), NONE);
    assert_eq!(table.at("two00000"), (270.0, 76.0));
    table.hand.escape();
    table.take_in();
    assert_eq!(table.at("two00000"), (216.0, 76.0));
    assert!(table.made.is_empty());
}

#[test]
fn a_handle_is_in_the_part_that_can_be_seen() {
    let mut table = table(&json!({"h": 3000}));
    let (_, y) = bar(&table, SpaceKind::Left);
    assert!(
        (y - 430.0).abs() < 0.01,
        "between 60 and the end of the canvas: {y}"
    );
    table.hand.scroll((0.0, -2000.0));
    let bars = table.hand.bars();
    assert!(
        bars.iter().all(|bar| bar.kind != SpaceKind::Top),
        "that one is out of sight"
    );
}

proptest! {
    #![proptest_config(ProptestConfig {
        rng_seed: RngSeed::Fixed(24),
        cases: 120,
        ..ProptestConfig::default()
    })]

    /// However it is turned and mirrored, a space gets as much larger as the
    /// pointer moves, and nothing else about the layer changes.
    #[test]
    fn a_space_follows_the_pointer_any_way_it_lies(
        layout in prop::sample::select(vec!["row", "column", "grid"]),
        angle in prop::sample::select(vec![0, 30, 90, 180, 217]),
        flip in prop::sample::select(vec!["none", "x", "y", "xy"]),
        zoom in prop::sample::select(vec![1.0, 2.0]),
        kind in 0..6_usize,
        by in -30_i32..60,
    ) {
        let kinds = [SpaceKind::Columns, SpaceKind::Rows, SpaceKind::Top, SpaceKind::Right, SpaceKind::Bottom, SpaceKind::Left];
        let kind = kinds[kind];
        let own = row(&json!({"layout": layout, "h": 240, "rotate": angle, "flip": flip}));
        let mut table = Table::new(&[own]);
        table.pick(&["bills000"]);
        table.zoom(zoom);
        let way = |table: &Table| {
            let part = Part::new(table.hand.view(), table.hand.page(), &path("bills000")).unwrap();
            table.hand.camera().way().after(&part.placed().way)
        };
        let middle = way(&table).apply(150.0, 60.0);
        table.hand.point(middle, NONE);
        let bars = table.hand.bars();
        let own = bars.iter().find(|bar| bar.kind == kind);
        prop_assume!(own.is_some());
        let from = own.unwrap().middle();
        let (x, y) = way(&table).back().unwrap().apply(from.0, from.1);
        let far = f64::from(by);
        let to = match kind {
            SpaceKind::Columns | SpaceKind::Left => (x + far, y),
            SpaceKind::Right => (x - far, y),
            SpaceKind::Rows | SpaceKind::Top => (x, y + far),
            SpaceKind::Bottom => (x, y - far),
        };
        let to = way(&table).apply(to.0, to.1);
        let was = table.keys("bills000");
        let before = Part::new(table.hand.view(), table.hand.page(), &path("bills000")).unwrap();
        let before = size_of(&before.node().layout, kind);
        table.drag(from, to);
        let after = Part::new(table.hand.view(), table.hand.page(), &path("bills000")).unwrap();
        let after = size_of(&after.node().layout, kind);
        let wanted = if by.abs() < 3 && zoom < 2.0 { before } else { (before + far).max(0.0) };
        // So little that it still counts as a click.
        prop_assert!((after - wanted).abs() < 1e-6 || (f64::from(by) * zoom).abs() <= STILL, "{kind:?} {before} {after} {wanted}");
        let mut now = table.keys("bills000");
        for key in ["gap", "padding"] {
            now.insert(key.into(), was[key].clone());
        }
        let mut wanted = was;
        for map in [&mut now, &mut wanted] {
            map.sort_keys();
        }
        prop_assert_eq!(now, wanted);
    }
}
