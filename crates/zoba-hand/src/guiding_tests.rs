//
//  Zoba
//  guiding_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for guides.

use proptest::{prelude::*, test_runner::RngSeed};
use serde_json::{Value as Json, json};

use super::*;
use crate::{
    Act, Extras, Keys,
    testing::{Table, page},
};

const NONE: Keys = Keys {
    shift: false,
    alt: false,
    command: false,
    control: false,
    space: false,
};
const EXACT: Keys = Keys {
    control: true,
    ..NONE
};

/// A design with a screen at 100, 60 of 200 by 300, and rulers.
fn table(guides: &Json) -> Table {
    let mut table = Table::new(
        &[json!({"id": "home0000", "type": "frame", "x": 100, "y": 60,
        "w": 200, "h": 300, "fill": "#FFFFFF", "children": [
            {"id": "card0000", "type": "rect", "x": 31, "y": 41, "w": 60, "h": 50}]})],
    );
    table.edit(|draft| draft.update_page(page(), json!({"guides": guides}).as_object().unwrap()));
    table.hand.show_extras(Extras {
        rulers: true,
        ..Extras::default()
    });
    table
}

fn guides(table: &Table) -> Json {
    let page = table.doc.page(page()).unwrap();
    let list = |all: &[Real]| all.iter().map(|at| at.get()).collect::<Vec<_>>();
    json!([list(&page.guides.x), list(&page.guides.y)])
}

#[test]
fn a_guide_is_pulled_out_of_a_ruler() {
    let mut table = table(&json!({}));
    table.pick(&["card0000"]);
    // An upright one from the left, and a level one from the top.
    table.start((10.0, 300.0), (450.4, 320.0), NONE);
    assert_eq!(table.hand.shows.says.as_deref(), Some("450"));
    table.finish((450.4, 320.0), NONE);
    assert_eq!(guides(&table), json!([[450.0], []]));
    table.drag((300.0, 5.0), (320.0, 512.0));
    assert_eq!(guides(&table), json!([[450.0], [512.0]]));
    assert_eq!(table.made, ["Added a guide", "Added a guide"]);
    assert!(table.picked().is_empty());
    let own = table.hand.guide.unwrap();
    assert_eq!((own.is_upright, own.at.get()), (false, 512.0));
    // Another one in the same place is the same one.
    table.drag((10.0, 300.0), (450.0, 300.0));
    assert_eq!(guides(&table), json!([[450.0], [512.0]]));
}

#[test]
fn nothing_happens_on_a_ruler_otherwise() {
    let mut table = table(&json!({}));
    table.pick(&["card0000"]);
    table.click((10.0, 300.0));
    table.click((10.0, 10.0));
    table.right_click((300.0, 10.0));
    assert_eq!(table.picked(), ["card0000"]);
    assert!(table.made.is_empty() && table.hand.guide.is_none());
    // Let go of before it is on the page, there is none.
    table.drag((10.0, 300.0), (12.0, 400.0));
    assert!(table.made.is_empty());
    assert_eq!(guides(&table), json!([[], []]));
    table.start((10.0, 300.0), (200.0, 400.0), NONE);
    table.hand.escape();
    table.take_in();
    assert_eq!(table.picked(), ["card0000"]);
    assert_eq!(guides(&table), json!([[], []]));
    // Without rulers it is the page.
    table.hand.show_extras(Extras::default());
    table.click((10.0, 300.0));
    assert!(table.picked().is_empty());
}

#[test]
fn a_guide_is_dragged_and_dropped_on_its_ruler() {
    let mut table = table(&json!({"x": [500, 600], "y": [80]}));
    table.hand.point((501.0, 500.0), NONE);
    assert_eq!(table.hand.hovered(), None);
    table.drag((501.0, 500.0), (540.0, 500.0));
    assert_eq!(guides(&table), json!([[540.0, 600.0], [80.0]]));
    assert_eq!(table.made, ["Moved a guide"]);
    table.drag((540.0, 500.0), (12.0, 500.0));
    assert_eq!(guides(&table), json!([[600.0], [80.0]]));
    assert_eq!(table.made[1], "Removed a guide");
    // Over a layer it is still the guide.
    table.drag((200.0, 81.0), (200.0, 207.0));
    assert_eq!(table.at("home0000"), (100.0, 60.0));
    // It caught on the middle of the screen, which is close.
    assert_eq!(guides(&table), json!([[600.0], [210.0]]));
}

#[test]
fn a_guide_catches_on_layers() {
    let mut table = table(&json!({}));
    table.drag((10.0, 300.0), (133.9, 300.0));
    assert_eq!(guides(&table)[0], json!([131.0]), "the left of the card");
    table.drag((10.0, 300.0), (133.9, 300.0));
    table.drag_with((10.0, 300.0), (196.4, 300.0), EXACT);
    assert_eq!(guides(&table)[0], json!([131.0, 196.0]));
    // What isn't on the canvas is nothing to catch on.
    table.hand.scroll((600.0, 0.0));
    table.drag((10.0, 300.0), (133.9, 300.0));
    assert_eq!(guides(&table)[0], json!([131.0, 196.0, 734.0]));
}

#[test]
fn the_selected_guide_goes_with_a_key() {
    let mut table = table(&json!({"x": [500], "y": [80]}));
    table.click((500.0, 500.0));
    assert!(table.hand.can(Act::Remove));
    table.hand.nudge((1.0, 0.0));
    table.take_in();
    table.hand.nudge((10.0, 5.0));
    table.take_in();
    assert_eq!(guides(&table), json!([[511.0], [80.0]]));
    table.hand.nudge((0.0, 1.0));
    table.take_in();
    assert_eq!(
        table.made.len(),
        2,
        "an upright one only goes left and right"
    );
    table.hand.act(Act::Remove);
    table.take_in();
    assert_eq!(guides(&table), json!([[], [80.0]]));
    assert!(!table.hand.can(Act::Remove));

    table.click((500.0, 80.0));
    assert!(table.hand.guide.is_some());
    table.hand.escape();
    assert!(table.hand.guide.is_none());
    table.click((500.0, 80.0));
    table.pick(&["card0000"]);
    assert!(table.hand.guide.is_none());
    assert!(table.hand.can(Act::NoGuides));
    table.hand.act(Act::NoGuides);
    table.take_in();
    assert_eq!(guides(&table), json!([[], []]));
    assert!(!table.hand.can(Act::NoGuides));
}

#[test]
fn a_guide_that_somebody_else_removes_is_let_go_of() {
    let mut table = table(&json!({"x": [500]}));
    table.click((500.0, 500.0));
    table.edit(|draft| {
        draft.update_page(page(), json!({"guides": {"y": [80]}}).as_object().unwrap())
    });
    assert!(table.hand.guide.is_none());
    // Ones that aren't shown can't be taken hold of, and nothing catches.
    table.hand.show_extras(Extras {
        guides: false,
        ..Extras::default()
    });
    table.click((500.0, 80.0));
    assert!(table.hand.guide.is_none());
    table.pick(&["home0000"]);
    table.drag((200.0, 300.0), (200.0, 318.0));
    assert_eq!(table.at("home0000"), (100.0, 78.0));
}

proptest! {
    #![proptest_config(ProptestConfig {
        rng_seed: RngSeed::Fixed(24),
        cases: 100,
        ..ProptestConfig::default()
    })]

    /// Wherever one looks from, a guide ends up under the pointer, and the
    /// others stay.
    #[test]
    fn a_guide_goes_where_it_is_dropped(
        zoom in prop::sample::select(vec![0.25, 0.7, 1.0, 3.0]),
        scroll in (-300.0..300.0_f64, -300.0..300.0_f64),
        is_upright: bool,
        to in (30.0..990.0_f64, 30.0..790.0_f64),
    ) {
        let mut table = table(&json!({"x": [-4000], "y": [-4000]}));
        table.zoom(zoom);
        table.hand.scroll(scroll);
        let from = if is_upright { (10.0, 400.0) } else { (400.0, 10.0) };
        table.drag_with(from, to, EXACT);
        let wanted = table.hand.camera().page(to);
        let wanted = along(wanted, is_upright).round() + 0.0;
        let all = guides(&table);
        let (own, other) = if is_upright { (&all[0], &all[1]) } else { (&all[1], &all[0]) };
        prop_assert_eq!(own, &json!([-4000.0, wanted]));
        prop_assert_eq!(other, &json!([-4000.0]));
    }
}
