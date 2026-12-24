//
//  Zoba
//  inspect_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for the panel as a whole.

use proptest::{prelude::*, sample::Index};
use serde_json::json;
use zoba_doc::{
    Document,
    testing::{Edit, blank, edits, map, play},
};
use zoba_file::{Path, testing::config};

use super::{Did, Panel};
use crate::{
    rows::Mark,
    testing::{Table, lines},
};

#[test]
fn the_panel_says_everything_about_a_layer() {
    let mut table = Table::new(&[
        json!({"id": "row00001", "type": "frame", "name": "Rent", "x": 24, "y": 120,
        "w": 312, "layout": "row", "gap": 12, "padding": [0, 18], "align": "center",
        "radius": 16, "fill": "#FFFFFF", "children": [
            {"id": "lab00001", "type": "text", "text": "Rent", "w": "fill"},
        ]}),
    ]);
    table.pick(&["row00001"]);
    let panel = table.panel();
    assert_eq!(&*panel.title, "Rent");
    assert_eq!(panel.mark, Some(Mark::Row));
    assert_eq!(panel.of, None);
    let expected = [
        "Size and place",
        "  X 24",
        "  Y 120",
        "  W 312",
        "  H Hug (19)",
        "  R 0°",
        "  Corner 16",
        "Layout",
        "  [Row]",
        "  Gap 12",
        "  Padding 0, 18",
        "  Align Centre",
        "  Go on in a new row when it is full [ ]",
        "  Cut off what sticks out [ ]",
        "Layer",
        "  Opacity 100%",
        "  [Normal]",
        "Fill",
        "  #FFFFFF, 100%",
        "Border",
        "Effects",
        "Note for agents",
        "",
    ];
    let own = lines(&panel);
    let own: Vec<&str> = own.iter().map(|line| line.trim_end()).collect();
    let expected: Vec<&str> = expected.iter().map(|line| line.trim_end()).collect();
    assert_eq!(own, expected);
}

#[test]
fn several_layers_show_what_they_share() {
    let mut table = Table::new(&[
        json!({"id": "one00001", "type": "rect", "x": 10, "w": 50, "h": 40, "fill": "#FF0000"}),
        json!({"id": "two00001", "type": "rect", "x": 90, "w": 50, "h": 60, "fill": "#FF0000",
            "opacity": 0.5}),
        json!({"id": "six00001", "type": "text", "text": "Hello", "y": 100}),
    ]);
    table.pick(&["one00001", "two00001"]);
    let panel = table.panel();
    assert_eq!(&*panel.title, "2 layers");
    assert_eq!(panel.mark, None);
    for (cell, said) in [
        ("x", "X Mixed"),
        ("y", "Y 0"),
        ("w", "W 50"),
        ("h", "H Mixed"),
        ("opacity", "Opacity Mixed"),
        ("fill.0", "#FF0000, 100%"),
    ] {
        assert_eq!(table.said(cell), said);
    }
    // What only some of them have is about those.
    table.pick(&["one00001", "six00001"]);
    assert_eq!(table.said("size"), "Size 16");
    assert_eq!(table.said("radius"), "Corner 0");
    assert_eq!(
        table.said("fill.0"),
        "Mixed (#FF0000), Mixed".replace(" (#FF0000), Mixed", ", 100%")
    );
}

#[test]
fn nothing_selected_has_no_panel() {
    let table = Table::new(&[json!({"id": "one00001", "type": "rect"})]);
    assert!(Panel::of(&table.hand, None).is_none());
}

/// What comes of some random edits, with a few variables to follow.
fn made(edits: &[Edit]) -> Document {
    let vars = json!({"ink": "#111111", "space": 12, "due": {"type": "text", "value": "Soon"}});
    let mut draft = zoba_doc::Draft::new(&blank());
    draft.set_vars(&map(&vars)).unwrap();
    let start = draft.finish().0;
    let own = (1..).zip(edits);
    own.fold(start, |doc, (seed, edit)| {
        play(&doc, edit, seed).map_or(doc, |(doc, _)| doc)
    })
}

/// Selects some of the layers on the page that is shown.
fn pick_some(table: &mut Table, some: &[Index]) -> bool {
    let page = table.hand.page();
    let own = table.doc.layers();
    let own = own.filter(|layer| table.doc.page_of(layer.id) == Some(page));
    let all: Vec<Path> = own.map(|layer| layer.id.into()).collect();
    if all.is_empty() {
        return false;
    }
    let some = some.iter().map(|at| at.get(&all).clone()).collect();
    table.hand.pick(some);
    !table.hand.picked().is_empty()
}

fn answer() -> impl Strategy<Value = Did> {
    let words = proptest::sample::select(
        &[
            "",
            " ",
            "12",
            "+3",
            "/2",
            "1,2",
            "1 2 3 4",
            "50%",
            "$ink",
            "$space",
            "$due",
            "$",
            "#FF000080",
            "red",
            "fill",
            "hug",
            "min 20",
            "max 1",
            "auto",
            "bold",
            "Rent",
            "\n",
            "tnum",
            "wght 300",
            "1fr hug",
            "-7.125",
            "1e9",
            "((",
        ][..],
    );
    prop_oneof![
        8 => words.clone().prop_map(|own| Did::Typed(own.to_owned())),
        3 => (-40.0..40.0).prop_map(Did::By),
        4 => (0usize..8).prop_map(Did::Chose),
        1 => (0usize..3, 0usize..7).prop_map(|(one, at)| Did::ChoseIn(one, at)),
        1 => (0usize..3, 0usize..3).prop_map(|(x, y)| Did::Spot(x, y)),
        3 => any::<bool>().prop_map(Did::Switched),
        1 => words.prop_map(|own| Did::Share(own.to_owned())),
        1 => (-40.0..40.0).prop_map(Did::ShareBy),
        1 => Just(Did::Removed),
        1 => (-1isize..2).prop_map(Did::Moved),
        1 => Just(Did::Follow("ink".into())),
        1 => Just(Did::Unfollow),
        1 => Just(Did::Named("mine".into())),
        1 => Just(Did::Reset),
        1 => Just(Did::Promised("part".into())),
    ]
}

proptest! {
    #![proptest_config(config(150))]

    #[test]
    fn what_a_field_says_can_be_typed_again(
        edits in edits(40),
        some in proptest::collection::vec(any::<Index>(), 1..3),
    ) {
        let mut table = Table::with(made(&edits));
        if !pick_some(&mut table, &some) {
            return Ok(());
        }
        // A page has no size to fill, so moving a layer there gives it its own.
        let fills = |path: &Path| {
            let layer = table.doc.layer(path.first()).unwrap();
            let keys = layer.to_json();
            let is_on_page = table.doc.page(layer.parent.first()).is_some();
            is_on_page && (keys.get("w") == Some(&json!("fill")) || keys.get("h") == Some(&json!("fill")))
        };
        prop_assume!(!table.hand.picked().iter().any(fills));
        let panel = table.panel();
        let cells = panel.sections.iter().flat_map(|section| &section.cells);
        for cell in cells {
            let Some(field) = cell.field().filter(|own| !own.is_off && !own.is_mixed) else {
                continue;
            };
            // A width below nothing is put right once somebody types it.
            if field.typed.contains('-') {
                table.typed(&cell.id, &field.typed);
            }
            let said = lines(&table.panel());
            let Some(field) = table.cell(&cell.id).field().cloned() else {
                continue;
            };
            table.typed(&cell.id, &field.typed);
            prop_assert_eq!(lines(&table.panel()), said, "after typing {}", cell.id);
        }
    }

    #[test]
    fn no_answer_breaks_a_design(
        edits in edits(40),
        steps in proptest::collection::vec(
            (proptest::collection::vec(any::<Index>(), 1..3), any::<Index>(), answer()),
            1..12,
        ),
    ) {
        let mut table = Table::with(made(&edits));
        for (some, at, did) in steps {
            if !pick_some(&mut table, &some) {
                return Ok(());
            }
            let panel = table.panel();
            let cells: Vec<_> = panel.sections.iter().flat_map(|section| &section.cells).collect();
            let cell = at.get(&cells);
            if let Some(change) = cell.write(&did) {
                // Shown first, the way it is while a label is dragged.
                if change.try_out(&mut table.hand) {
                    table.hand.keep_tried();
                } else {
                    change.make(&mut table.hand);
                }
                table.take_in();
            }
            prop_assert_eq!(table.doc.check(), Ok(()), "after {:?} in {}", did, cell.id);
            let text = zoba_file::write(&table.doc.to_file(|_| true));
            let read = zoba_file::read(&text).unwrap();
            prop_assert_eq!(read.problems.len(), 0, "{:?}", read.problems);
        }
    }
}
