//
//  Zoba
//  clip_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for copying, pasting and duplicating.

use proptest::prelude::*;
use serde_json::{Value as Json, json};
use zoba_doc::testing::{map, path};
use zoba_view::Camera;

use super::*;
use crate::{Act, Step, testing::Table};

fn rect(id: &str, [x, y, w, h]: [i32; 4]) -> Json {
    json!({"id": id, "type": "rect", "x": x, "y": y, "w": w, "h": h, "fill": "#17231F"})
}

fn home() -> Table {
    Table::new(&[
        json!({"id": "screen01", "type": "frame", "name": "Home", "w": 400, "h": 300, "fill": "#FFFFFF", "children": [
            {"id": "title001", "type": "text", "name": "Title", "text": "Rent", "x": 20, "y": 20},
            {"id": "list0001", "type": "frame", "name": "List", "layout": "column", "gap": 10, "x": 20, "y": 60, "w": 300, "h": 200, "children": [
                {"id": "row00001", "type": "frame", "name": "Row", "w": "fill", "h": 40, "children": [
                    {"id": "word0001", "type": "text", "text": "Fibre", "x": 5, "y": 5},
                ]},
                {"id": "row00002", "type": "rect", "w": 100, "h": 40},
            ]},
        ]}),
        json!({"id": "screen02", "type": "frame", "name": "Due", "x": 480, "w": 400, "h": 300, "children": [
            {"id": "other001", "type": "frame", "name": "Other", "layout": "column", "x": 10, "y": 10, "w": 200, "h": 100},
            {"id": "small001", "type": "frame", "name": "Small", "x": 300, "y": 200, "w": 30, "h": 30},
        ]}),
    ])
}

/// Another design, with an ID of its own.
fn elsewhere(layers: &[Json]) -> Table {
    let mut table = Table::new(layers);
    let text = zoba_file::write(&table.doc.to_file(|_| true));
    let text = text.replace(&table.doc.id().to_string(), "e1sewhere".get(..8).unwrap());
    table.doc = Document::from_file(zoba_file::read(&text).unwrap().file);
    table.hand.meet(2, &table.doc);
    table
}

fn copy(table: &mut Table, layers: &[&str]) -> Copied {
    table.pick(layers);
    table.hand.copy(None).unwrap()
}

fn paste(table: &mut Table, copied: &Copied, spot: Spot) -> Vec<String> {
    let design = copied.design.as_ref().unwrap();
    assert!(table.hand.paste(design, spot, None));
    table.take_in();
    assert!(table.refused.is_empty(), "{:?}", table.refused);
    table.doc.check().unwrap();
    table.picked()
}

fn one(picked: Vec<String>) -> String {
    let [only] = <[String; 1]>::try_from(picked).unwrap();
    only
}

#[test]
fn a_layer_is_pasted_over_itself() {
    let mut table = home();
    let copied = copy(&mut table, &["title001"]);
    assert_eq!(copied.words, "Rent");
    let new = one(paste(&mut table, &copied, Spot::Usual));
    assert_eq!(table.at(&new), (20.0, 20.0));
    assert_eq!(table.doc_order("screen01"), ["title001", &new, "list0001"]);
    assert_eq!(table.made, ["Pasted Title"]);
    // With nothing selected it goes where it was as well.
    table.pick(&[]);
    let again = one(paste(&mut table, &copied, Spot::Usual));
    assert_eq!(table.parent(&again), "screen01");
    assert_eq!(table.at(&again), (20.0, 20.0));
}

#[test]
fn a_layer_goes_into_the_frame_that_is_selected() {
    let mut table = home();
    let copied = copy(&mut table, &["title001"]);
    table.pick(&["screen02"]);
    let new = one(paste(&mut table, &copied, Spot::Usual));
    assert_eq!(table.parent(&new), "screen02");
    assert_eq!(table.at(&new), (500.0, 20.0), "as far from its corner");
    // Where there is no room for that, it goes in the middle.
    table.pick(&["small001"]);
    let new = one(paste(&mut table, &copied, Spot::Usual));
    let [x, y, w, h] = table.place(&new);
    assert_eq!(table.parent(&new), "small001");
    assert!((x + w / 2.0 - 795.0).abs() <= 1.0 && (y + h / 2.0 - 215.0).abs() <= 1.0);
    // Several frames each get one.
    table.pick(&["screen02", "small001"]);
    let new = paste(&mut table, &copied, Spot::Usual);
    assert_eq!(new.len(), 1, "the small one is in the other");
    table.pick(&["screen01", "screen02"]);
    let new = paste(&mut table, &copied, Spot::Usual);
    let parents: Vec<String> = new.iter().map(|id| table.parent(id)).collect();
    assert_eq!(parents, ["screen01", "screen02"]);
}

#[test]
fn what_fills_a_layout_fills_the_next_one() {
    let mut table = home();
    let copied = copy(&mut table, &["row00001"]);
    println!("{}", copied.design.as_ref().unwrap());
    assert_eq!(copied.words, "Fibre");
    table.pick(&["other001"]);
    let new = one(paste(&mut table, &copied, Spot::Usual));
    assert_eq!(table.keys(&new)["w"], "fill");
    assert_eq!(table.place(&new), [490.0, 10.0, 200.0, 40.0]);
    assert_eq!(table.doc_order(&new).len(), 1, "with what is in it");
    // On the page there is nothing to fill.
    let middle = table.hand.camera().canvas((1200.0, 100.0));
    let new = one(paste(&mut table, &copied, Spot::At(middle.0, middle.1)));
    assert_eq!(table.place(&new), [1050.0, 80.0, 300.0, 40.0]);
    // Beside a row of the same list it is one more row.
    table.pick(&["row00001"]);
    let new = one(paste(&mut table, &copied, Spot::Usual));
    assert_eq!(table.doc_order("list0001"), ["row00001", &new, "row00002"]);
    assert_eq!(table.place(&new), [20.0, 110.0, 300.0, 40.0]);
}

#[test]
fn a_screen_goes_beside_the_others() {
    let mut table = home();
    let copied = copy(&mut table, &["screen01"]);
    assert_eq!(copied.words, "Rent\nFibre");
    let new = one(paste(&mut table, &copied, Spot::Usual));
    assert_eq!(table.parent(&new), zoba_doc::testing::PAGE);
    assert_eq!(table.at(&new), (960.0, 0.0), "80 apart, as the others are");
    // Into a frame that is large enough it can go, and otherwise not.
    table.pick(&["screen02"]);
    let new = one(paste(&mut table, &copied, Spot::Usual));
    assert_eq!(table.parent(&new), zoba_doc::testing::PAGE);
}

#[test]
fn other_places_to_paste() {
    let mut table = home();
    let copied = copy(&mut table, &["row00002"]);
    table.pick(&["screen02"]);
    let new = one(paste(&mut table, &copied, Spot::Over));
    assert_eq!(table.parent(&new), zoba_doc::testing::PAGE);
    assert_eq!(table.place(&new), [630.0, 130.0, 100.0, 40.0]);
    table.pick(&["title001"]);
    let new = one(paste(&mut table, &copied, Spot::Instead));
    assert_eq!(table.at(&new), (20.0, 20.0));
    assert_eq!(table.doc_order("screen01"), [new.as_str(), "list0001"]);
    table.pick(&["row00001"]);
    let new = one(paste(&mut table, &copied, Spot::Instead));
    assert_eq!(table.doc_order("list0001"), [new.as_str(), "row00002"]);
    // In a layout a point says between which others.
    let at = table.hand.camera().canvas((60.0, 62.0));
    let new = one(paste(&mut table, &copied, Spot::At(at.0, at.1)));
    assert_eq!(table.doc_order("list0001")[0], new);
}

#[test]
fn what_cannot_be_seen_is_pasted_where_one_looks() {
    let mut table = home();
    let copied = copy(&mut table, &["title001"]);
    table.pick(&[]);
    table.hand.look_from(Camera {
        x: 5000.0,
        y: 5000.0,
        zoom: 1.0,
    });
    let new = one(paste(&mut table, &copied, Spot::Usual));
    let [x, y, w, h] = table.place(&new);
    assert!((x + w / 2.0 - 5500.0).abs() <= 1.0 && (y + h / 2.0 - 5400.0).abs() <= 1.0);
    // What lands elsewhere is brought into view.
    table.pick(&["title001"]);
    let new = one(paste(&mut table, &copied, Spot::Usual));
    assert_eq!(table.at(&new), (20.0, 20.0));
    let seen = table.hand.camera().seen((1000.0, 800.0));
    assert!(seen.holds(25.0, 25.0));
}

#[test]
fn cutting_takes_it_out() {
    let mut table = home();
    table.pick(&["list0001"]);
    let copied = table.hand.cut(None).unwrap();
    table.take_in();
    assert_eq!(table.doc_order("screen01"), ["title001"]);
    assert_eq!(table.made, ["Cut List"]);
    assert!(table.picked().is_empty());
    // It comes back with its own ID, since that is free again.
    let new = one(paste(&mut table, &copied, Spot::Usual));
    assert_eq!(new, "list0001");
    assert_eq!(table.at("row00001"), (20.0, 60.0));
    table.pick(&[]);
    assert!(table.hand.cut(None).is_none());
    assert!(table.hand.copy(None).is_none());
}

#[test]
fn while_typing_only_words_are_copied() {
    let mut table = home();
    table.hand.write_in(&path("title001"));
    let copied = table.hand.cut(None).unwrap();
    table.take_in();
    assert_eq!((copied.design, copied.words.as_str()), (None, "Rent"));
    assert_eq!(table.keys("title001")["text"], "");
    assert!(table.hand.copy(None).is_none(), "nothing is selected");
    table.hand.put_words("Due\r\nFriday", Spot::Usual);
    table.take_in();
    assert_eq!(table.keys("title001")["text"], "Due\nFriday");
    table.hand.step(Step::Start, true);
    assert_eq!(table.hand.copy(None).unwrap().words, "Due\nFriday");
}

#[test]
fn words_become_a_text() {
    let mut table = home();
    table.pick(&["other001"]);
    table.hand.put_words("Rent is due\n", Spot::Usual);
    table.take_in();
    let new = one(table.picked());
    assert_eq!(table.keys(&new)["text"], "Rent is due");
    assert_eq!(table.parent(&new), "other001");
    assert_eq!(table.made, ["Added text"]);
    table.pick(&[]);
    table
        .hand
        .put_words(&"word ".repeat(40), Spot::At(700.0, 600.0));
    table.take_in();
    let new = one(table.picked());
    assert_eq!(table.place(&new)[2], 600.0, "long lines break");
    table.hand.put_words("  \n", Spot::Usual);
    table.take_in();
    assert_eq!(table.made.len(), 2);
}

#[test]
fn pictures_are_put_in() {
    let mut table = home();
    let picture = {
        let mut surface = skia_safe::surfaces::raster_n32_premul((300, 150)).unwrap();
        surface.canvas().clear(skia_safe::Color::RED);
        let image = surface.image_snapshot();
        image.encode(None, skia_safe::EncodedImageFormat::PNG, None)
    };
    let ready = Ready::picture("receipt", picture.unwrap().as_bytes().to_vec(), 200.0).unwrap();
    table.hand.put(&ready, Spot::At(700.0, 500.0));
    table.take_in();
    let new = one(table.picked());
    assert_eq!(table.place(&new), [600.0, 450.0, 200.0, 100.0]);
    let keys = table.keys(&new);
    let asset = keys["fill"]["asset"].as_str().unwrap();
    assert!(table.doc.asset(&asset.parse().unwrap()).is_some());
    assert_eq!(table.made, ["Added receipt"]);
}

#[test]
fn layers_go_to_another_design() {
    let mut table = home();
    table.edit(|draft| {
        draft.set_vars(&map(&json!({"brand": "#2F9E80"})))?;
        draft.update(&path("row00002"), &map(&json!({"fill": "$brand"})))
    });
    let copied = copy(&mut table, &["list0001"]);
    let mut other = elsewhere(&[json!({"id": "screen09", "type": "frame", "w": 500, "h": 500})]);
    other.pick(&["screen09"]);
    let new = one(paste(&mut other, &copied, Spot::Usual));
    assert_eq!(new, "list0001");
    assert_eq!(other.at("list0001"), (20.0, 60.0));
    assert_eq!(other.keys("row00002")["fill"], "$brand");
    assert!(other.doc.var("brand").is_some());
    // On the page it is in the middle of what one sees.
    other.pick(&[]);
    other.hand.look_from(Camera {
        x: 1000.0,
        y: 0.0,
        zoom: 1.0,
    });
    let new = one(paste(&mut other, &copied, Spot::Usual));
    assert_eq!(other.place(&new), [1350.0, 300.0, 300.0, 200.0]);
}

#[test]
fn libraries_are_found_from_wherever_a_design_is() {
    let mut table = home();
    table.edit(|draft| {
        draft.add_library("kit", "../kit/ui.zob")?;
        draft.update(&path("row00002"), &map(&json!({"fill": "$kit:brand"})))
    });
    table.pick(&["row00002"]);
    let work = if cfg!(windows) { "C:/work" } else { "/work" };
    let work = FilePath::new(work);
    let copied = table.hand.copy(Some(&work.join("designs"))).unwrap();
    let mut other = elsewhere(&[]);
    let design = copied.design.unwrap();
    assert!(design.replace(r"\\", "/").contains("/work/kit/ui.zob"));
    let folder = work.join("other/deep");
    assert!(other.hand.paste(&design, Spot::Usual, Some(&folder)));
    other.take_in();
    assert_eq!(&*other.doc.libraries()[0].file, "../../kit/ui.zob");
}

#[test]
fn parts_of_a_component_become_plain_layers() {
    let mut table = Table::new(&[
        json!({"id": "chip0001", "type": "frame", "name": "Chip", "component": true, "w": 60, "h": 20, "children": [
            {"id": "dot00001", "type": "ellipse", "x": 5, "y": 5, "w": 10, "h": 10, "fill": "#FF0000"},
        ]}),
        json!({"id": "use00001", "type": "use", "of": "chip0001", "x": 200, "override": {"dot00001": {"fill": "#00FF00"}}}),
    ]);
    let copied = copy(&mut table, &["use00001/dot00001"]);
    table.pick(&[]);
    let new = one(paste(&mut table, &copied, Spot::Usual));
    assert_eq!(table.keys(&new)["fill"], "#00FF00");
    assert_eq!(table.place(&new), [205.0, 5.0, 10.0, 10.0]);
    // The same when the part itself is still selected.
    table.pick(&["use00001/dot00001"]);
    let new = one(paste(&mut table, &copied, Spot::Usual));
    assert_eq!(table.place(&new), [205.0, 5.0, 10.0, 10.0]);
    // A component that is pasted beside itself is one more use of it.
    let copied = copy(&mut table, &["chip0001"]);
    let new = one(paste(&mut table, &copied, Spot::Usual));
    assert_eq!(table.keys(&new)["of"], "chip0001");
}

#[test]
fn something_else_is_not_a_design() {
    let mut table = home();
    assert!(!table.hand.paste("Rent is due", Spot::Usual, None));
    let empty = zoba_file::write(&elsewhere(&[]).doc.to_file(|_| true));
    assert!(!table.hand.paste(&empty, Spot::Usual, None));
    table.take_in();
    assert!(table.made.is_empty());
}

fn duplicate(table: &mut Table) -> Vec<String> {
    table.hand.act(Act::Duplicate);
    table.take_in();
    table.picked()
}

#[test]
fn duplicates_follow_the_first_one() {
    let mut table = home();
    table.pick(&["title001"]);
    let first = one(duplicate(&mut table));
    assert_eq!(table.at(&first), (20.0, 20.0));
    assert_eq!(table.doc_order("screen01")[1], first);
    table.hand.nudge((0.0, 40.0));
    table.take_in();
    let second = one(duplicate(&mut table));
    assert_eq!(table.at(&second), (20.0, 100.0), "as far again");
    let third = one(duplicate(&mut table));
    assert_eq!(table.at(&third), (20.0, 140.0));
    // In a layout it comes after the original.
    table.pick(&["row00001"]);
    let row = one(duplicate(&mut table));
    assert_eq!(table.doc_order("list0001"), ["row00001", &row, "row00002"]);
    assert_eq!(table.keys(&row)["w"], "fill");
    assert_eq!(table.doc_order(&row).len(), 1);
}

#[test]
fn screens_are_duplicated_beside_the_others() {
    let mut table = home();
    table.pick(&["screen01"]);
    let new = one(duplicate(&mut table));
    assert_eq!(table.at(&new), (960.0, 0.0));
    let new = one(duplicate(&mut table));
    assert_eq!(table.at(&new), (1920.0, 0.0), "as far again");
    table.pick(&["screen01", "screen02"]);
    let new = duplicate(&mut table);
    assert_eq!(new.len(), 2);
    let [a, b] = [&new[0], &new[1]].map(|id| table.at(id));
    assert_eq!(b.0 - a.0, 480.0);
}

#[test]
fn copies_that_were_dragged_are_followed_too() {
    let mut table = Table::new(&[rect("one00001", [0, 0, 20, 20])]);
    table.pick(&["one00001"]);
    let alt = crate::Keys {
        alt: true,
        ..crate::Keys::default()
    };
    table.drag_with((10.0, 10.0), (60.0, 10.0), alt);
    let new = one(duplicate(&mut table));
    assert_eq!(table.at(&new), (100.0, 0.0));
}

#[test]
fn a_component_is_duplicated_as_a_use() {
    let mut table = Table::new(&[
        json!({"id": "chip0001", "type": "frame", "name": "Chip", "component": true, "x": 30, "y": 40, "w": 60, "h": 20}),
    ]);
    table.pick(&["chip0001"]);
    let new = one(duplicate(&mut table));
    assert_eq!(table.keys(&new)["type"], "use");
    assert_eq!(table.at(&new), (30.0, 40.0));
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 80,
        rng_seed: proptest::test_runner::RngSeed::Fixed(24),
        ..ProptestConfig::default()
    })]

    /// What is copied and pasted looks the same, wherever it was and however
    /// it is turned.
    #[test]
    fn what_is_pasted_looks_the_same(
        turn in 0..360_i32,
        flip in 0..4_usize,
        around in 0..360_i32,
        place in (0..300_i32, 0..300_i32),
        cuts in any::<bool>(),
    ) {
        let flip = [json!(null), json!("x"), json!("y"), json!("xy")][flip].clone();
        let mut table = Table::new(&[json!({"id": "frame001", "type": "frame", "x": 50, "y": 80, "w": 400, "h": 400, "rotate": around, "children": [
            {"id": "group001", "type": "group", "x": place.0, "y": place.1, "rotate": turn, "flip": flip, "children": [
                rect("in000001", [0, 0, 30, 20]), rect("in000002", [40, 10, 10, 50]),
            ]},
        ]})]);
        let ids = ["group001", "in000001", "in000002"];
        let before = ids.map(|id| table.corners(id));
        table.pick(&["group001"]);
        let copied = if cuts { table.hand.cut(None) } else { table.hand.copy(None) };
        table.take_in();
        let copied = copied.unwrap();
        let group = one(paste(&mut table, &copied, Spot::Usual));
        let mut now = vec![table.corners(&group)];
        now.extend(table.doc_order(&group).iter().map(|id| table.corners(id)));
        let start = |corners: &[[(f64, f64); 4]]| corners[0][0];
        let by = {
            let (from, to) = (start(&before), start(&now));
            (to.0 - from.0, to.1 - from.1)
        };
        for (was, is) in before.iter().flatten().zip(now.iter().flatten()) {
            let off = (is.0 - was.0 - by.0).hypot(is.1 - was.1 - by.1);
            prop_assert!(off < 0.05, "{was:?} {is:?}");
        }
    }
}
