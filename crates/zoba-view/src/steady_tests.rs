//
//  Zoba
//  steady_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for turned layers that stay where they are.

use proptest::{prelude::*, test_runner::RngSeed};
use serde_json::{Value as Json, json};
use zoba_doc::Users;
use zoba_doc::testing::{design, map, path};

use super::*;
use crate::testing::studio;

type Corners = [(f64, f64); 4];

/// Where the corners of layers are on the page after a change, before it and
/// with it steadied.
fn steadied(
    layers: &[Json],
    watch: &[&str],
    placed: &[&str],
    change: impl FnOnce(&mut Draft),
) -> (Vec<Corners>, Vec<Corners>) {
    let doc = design(layers);
    let views = Views::new(&studio());
    let before = views.of(&doc);
    let corners = |view: &View| -> Vec<Corners> {
        let each = watch.iter().map(|id| {
            let laid = view.holder(&path(id)).unwrap();
            laid.find(&path(id)).unwrap().corners()
        });
        each.collect()
    };
    let was = corners(&before);
    let mut draft = Draft::new(&doc);
    change(&mut draft);
    let placed: Vec<Path> = placed.iter().map(|id| path(id)).collect();
    views.steady(&mut draft, &before, &placed).unwrap();
    (was, corners(&views.of(draft.doc())))
}

fn is_close(one: &[Corners], other: &[Corners]) -> bool {
    let pairs = one.iter().flatten().zip(other.iter().flatten());
    pairs
        .into_iter()
        .all(|(one, other)| (one.0 - other.0).hypot(one.1 - other.1) < 0.01)
}

fn rect(id: &str, [x, y, w, h]: [i32; 4]) -> Json {
    json!({"id": id, "type": "rect", "x": x, "y": y, "w": w, "h": h})
}

fn turned() -> Json {
    json!({"id": "group001", "type": "group", "x": 100, "y": 80, "rotate": 30, "children": [
        rect("one00001", [0, 0, 40, 40]), rect("two00001", [60, 0, 40, 40]),
    ]})
}

#[test]
fn what_is_turned_stays_when_its_box_changes() {
    let grow = |draft: &mut Draft| {
        draft
            .update(&path("two00001"), &map(&json!({"w": 90, "h": 70})))
            .unwrap();
    };
    let (was, is) = steadied(&[turned()], &["one00001"], &[], grow);
    assert!(is_close(&was, &is), "{was:?} {is:?}");
    // Unless it is where it should be.
    let (was, is) = steadied(&[turned()], &["one00001"], &["group001"], grow);
    assert!(!is_close(&was, &is));
    // Or the change moved it.
    let (was, is) = steadied(&[turned()], &["one00001"], &[], |draft| {
        grow(draft);
        draft
            .update(&path("group001"), &map(&json!({"x": 130})))
            .unwrap();
    });
    assert!(!is_close(&was, &is));
}

#[test]
fn words_grow_from_where_they_start() {
    let words = |more: Json| {
        let mut layer = json!({"id": "word0001", "type": "text", "text": "Rent", "x": 200, "y": 90, "rotate": 40});
        layer
            .as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        layer
    };
    let write = |draft: &mut Draft| {
        draft
            .update(&path("word0001"), &map(&json!({"text": "Rent for May"})))
            .unwrap();
    };
    let (was, is) = steadied(&[words(json!({}))], &["word0001"], &[], write);
    assert!((was[0][0].0 - is[0][0].0).abs() < 0.01 && (was[0][0].1 - is[0][0].1).abs() < 0.01);
    assert!((was[0][1].0 - is[0][1].0).abs() > 10.0);
    // One that is placed from the right grows to the left.
    let screen = json!({"id": "screen01", "type": "frame", "w": 300, "h": 200, "children": [
        words(json!({"pin": "right", "x": 20})),
    ]});
    let (was, is) = steadied(&[screen], &["word0001"], &[], write);
    assert!((was[0][1].0 - is[0][1].0).abs() < 0.01 && (was[0][1].1 - is[0][1].1).abs() < 0.01);
    assert!((was[0][0].0 - is[0][0].0).abs() > 10.0);
    // A layout says itself where everything in it is.
    let row = json!({"id": "row00001", "type": "frame", "layout": "row", "children": [words(json!({"x": null, "y": null}))]});
    let doc = design(&[row]);
    let views = Views::new(&studio());
    let before = views.of(&doc);
    let mut draft = Draft::new(&doc);
    write(&mut draft);
    views.steady(&mut draft, &before, &[]).unwrap();
    let layer = draft.doc().layer(path("word0001").first()).unwrap();
    assert!(layer.get(Key::X).is_none() && layer.get(Key::Y).is_none());
}

#[test]
fn hidden_and_new_layers_are_no_trouble() {
    let (was, is) = steadied(&[turned()], &["two00001"], &[], |draft| {
        let keys = map(&json!({"hidden": true}));
        draft.update(&path("one00001"), &keys).unwrap();
        let new = json!({"type": "text", "text": "New", "rotate": 20});
        draft
            .insert_json(&path("group001"), zoba_doc::At::Start, &new)
            .unwrap();
    });
    assert!(is_close(&was, &is));
    let mut all = turned();
    all["hidden"] = json!(true);
    let doc = design(&[all]);
    let views = Views::new(&studio());
    let mut draft = Draft::new(&doc);
    draft.remove(&path("one00001"), Users::Refuse).unwrap();
    views.steady(&mut draft, &views.of(&doc), &[]).unwrap();
}

/// A change to one layer of the design below.
#[derive(Clone, Debug)]
enum Change {
    Keys(Json),
    Remove,
    MoveOut,
    Beside(Json),
}

fn change() -> impl Strategy<Value = Change> {
    let number = || -80..160_i32;
    prop_oneof![
        (number(), number()).prop_map(|(x, y)| Change::Keys(json!({"x": x, "y": y}))),
        (1..200_i32, 1..200_i32).prop_map(|(w, h)| Change::Keys(json!({"w": w, "h": h}))),
        (0..360_i32).prop_map(|rotate| Change::Keys(json!({"rotate": rotate}))),
        Just(Change::Keys(json!({"hidden": true}))),
        Just(Change::Remove),
        Just(Change::MoveOut),
        (number(), number()).prop_map(|(x, y)| Change::Beside(
            json!({"type": "rect", "x": x, "y": y, "w": 30, "h": 9})
        )),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig {
        rng_seed: RngSeed::Fixed(24),
        cases: 200,
        ..ProptestConfig::default()
    })]

    #[test]
    fn only_what_changes_moves(
        turns in prop::array::uniform3(0..360_i32),
        flips in prop::array::uniform3(prop::sample::select(vec!["none", "x", "y", "xy"])),
        pin in prop::sample::select(vec!["left", "right", "center", "bottom"]),
        change in change(),
    ) {
        let layers = [json!({
            "id": "screen01", "type": "frame", "w": 500, "h": 400, "rotate": turns[0], "flip": flips[0], "children": [
                {"id": "outer001", "type": "group", "x": 90, "y": 70, "pin": pin, "rotate": turns[1], "flip": flips[1], "children": [
                    rect("out00001", [10, 10, 50, 20]),
                    {"id": "inner001", "type": "group", "x": 30, "y": 60, "rotate": turns[2], "flip": flips[2], "children": [
                        rect("in000001", [0, 0, 30, 30]), rect("in000002", [40, 20, 30, 30]),
                    ]},
                ]},
            ],
        })];
        let watch = ["screen01", "out00001", "in000001"];
        let own = path("in000002");
        let (was, is) = steadied(&layers, &watch, &[], |draft| {
            match &change {
                Change::Keys(keys) => draft.update(&own, &map(keys)),
                Change::Remove => draft.remove(&own, Users::Refuse),
                Change::MoveOut => draft.move_to(&own, &path("screen01"), zoba_doc::At::End),
                Change::Beside(layer) => draft
                    .insert_json(&path("inner001"), zoba_doc::At::End, layer)
                    .map(drop),
            }
            .unwrap();
        });
        prop_assert!(is_close(&was, &is), "{was:?}\n{is:?}");
    }
}
