//
//  Zoba
//  tool_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for the tools and what they put on a page.

use std::sync::Arc;

use zoba_doc::{At, Document, Draft};
use zoba_file::AssetData;

use super::*;
use crate::{Spot, testing::Table};

const DRAWING: &[u8] = b"<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 400 100\"/>";

fn put(table: &mut Table, ready: &Ready) -> String {
    table.hand.put(ready, Spot::At(500.0, 400.0));
    table.take_in();
    assert!(table.refused.is_empty(), "{:?}", table.refused);
    let [only] = <[String; 1]>::try_from(table.picked()).unwrap();
    only
}

fn picture_of(doc: &Document, layer: &JsonMap) -> String {
    let asset = layer["fill"]["asset"].as_str().unwrap();
    let asset = doc.asset(&asset.parse().unwrap()).unwrap();
    match &asset.data {
        AssetData::Text(text) => text.to_string(),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_picture_is_as_large_as_it_is() {
    let mut table = Table::new(&[]);
    let ready = Ready::picture("Logo", DRAWING.to_vec(), 2000.0).unwrap();
    assert_eq!(ready.size, (400.0, 100.0));
    let new = put(&mut table, &ready);
    assert_eq!(table.place(&new), [300.0, 350.0, 400.0, 100.0]);
    assert_eq!(table.made, ["Added Logo"]);
    assert_eq!(
        picture_of(&table.doc, &table.keys(&new)).as_bytes(),
        DRAWING
    );
    // The same one again is only kept once.
    put(&mut table, &ready);
    assert_eq!(table.doc.assets().count(), 1);
}

#[test]
fn a_large_picture_is_made_smaller() {
    let ready = |most| Ready::picture("Logo", DRAWING.to_vec(), most).unwrap();
    assert_eq!(ready(200.0).size, (200.0, 50.0));
    assert_eq!(ready(1.0).size, (1.0, 1.0), "but it stays there");
    let unsized_one = Ready::picture("Logo", b"<svg/>".to_vec(), 2000.0).unwrap();
    assert_eq!(unsized_one.size, (300.0, 150.0));
    assert!(Ready::picture("Notes", b"Rent".to_vec(), 2000.0).is_err());
}

#[test]
fn a_drawing_gets_smaller_with_everything_in_it() {
    let layer = json!({"type": "frame", "name": "Logo", "w": 400, "h": 100, "clip": true, "children": [
        {"type": "rect", "x": 20, "y": 40, "w": 60, "h": 20, "radius": 8, "fill": {"paint": "image", "asset": "logo-1"}}]});
    let mut asset = Asset::text("logo.svg", "image/svg+xml", "<svg/>");
    asset.id = "logo-1".parse().unwrap();
    let layer = layer.as_object().unwrap().clone();
    let ready = Ready::drawing("Logo", layer, (400.0, 100.0), vec![asset]);
    let mut table = Table::new(&[
        json!({"id": "card0001", "type": "frame", "x": 0, "y": 0, "w": 200, "h": 200, "fill": "#FFFFFF"}),
    ]);
    // As large as it is on the page, and as large as fits in a card.
    let whole = put(&mut table, &ready);
    assert_eq!(table.place(&whole), [300.0, 350.0, 400.0, 100.0]);
    let inside = |table: &Table, id: &str| {
        let children = table.doc.children(&id.parse().unwrap());
        table.keys(&children[0].to_string())
    };
    assert_eq!(inside(&table, &whole)["radius"], 8);
    table.pick(&[]);
    table.hand.put(&ready, Spot::At(100.0, 100.0));
    table.take_in();
    let small = table.picked().remove(0);
    assert_eq!(table.place(&small), [0.0, 75.0, 200.0, 50.0]);
    let part = inside(&table, &small);
    assert_eq!(
        (&part["x"], &part["w"], &part["radius"]),
        (&json!(10), &json!(30), &json!(4))
    );
    assert_eq!(table.doc.assets().count(), 1);
}

#[test]
fn a_different_picture_of_the_same_name_stays_what_it_is() {
    let mut table = Table::new(&[]);
    let ready = Ready::picture("Logo", DRAWING.to_vec(), 2000.0).unwrap();
    let name = ready.assets[0].id.clone();
    let mut other = Asset::text("other", "image/svg+xml", "<svg/>");
    other.id = name.clone();
    table.edit(|draft| {
        assert_eq!(draft.add_asset(other), name);
        Ok(())
    });
    let new = put(&mut table, &ready);
    let keys = table.keys(&new);
    assert_ne!(keys["fill"]["asset"], name.as_str());
    assert_eq!(picture_of(&table.doc, &keys).as_bytes(), DRAWING);
}

#[test]
fn everything_that_can_be_drawn_is_a_layer() {
    let shapes = [
        Shape::Frame,
        Shape::Rect,
        Shape::Ellipse,
        Shape::Polygon,
        Shape::Line,
        Shape::Text,
        Shape::Note,
        Shape::Web,
    ];
    let table = Table::new(&[]);
    for shape in shapes {
        let mut draft = Draft::new(&table.doc);
        let layer = Json::Object(shape.layer());
        let page = crate::testing::page().into();
        draft.insert_json(&page, At::End, &layer).unwrap();
        assert!(draft.warnings().is_empty(), "{shape:?}");
        let (w, h) = shape.usual_size();
        assert!(w > 0.0 && h > 0.0);
        assert!(shape.name().starts_with('a') || shape == Shape::Text);
    }
}

#[test]
fn pictures_get_smaller_to_fit_in_a_frame() {
    let screen = json!({"id": "screen00", "type": "frame", "x": 0, "y": 0, "w": 200, "h": 300});
    let list = json!({"id": "list0000", "type": "frame", "layout": "column", "x": 400, "y": 0,
        "w": 100, "h": 300});
    let mut table = Table::new(&[screen, list]);
    let ready = |name| Ready::picture(name, DRAWING.to_vec(), 2000.0).unwrap();
    table.pick(&["screen00"]);
    table.hand.put(&ready("Logo"), Spot::Usual);
    table.take_in();
    let new = table.picked()[0].clone();
    assert_eq!(table.place(&new), [0.0, 125.0, 200.0, 50.0]);
    // Where somebody clicks, too.
    table.hand.take(Tool::Put(Arc::new(ready("Logo"))));
    table.click((100.0, 50.0));
    let id = table.picked()[0].clone();
    assert_eq!(table.place(&id), [0.0, 25.0, 200.0, 50.0]);
    // Several stand side by side, and are one change.
    table.pick(&["screen00"]);
    let count = table.made.len();
    let all = [ready("One"), ready("Two")];
    table.hand.put_pictures(&all, Spot::Usual);
    table.take_in();
    let picked = table.picked();
    assert_eq!(table.place(&picked[0]), [0.0, 138.0, 98.0, 24.0]);
    assert_eq!(table.place(&picked[1]), [102.0, 138.0, 98.0, 24.0]);
    assert_eq!(table.made[count..], ["Added 2 pictures"]);
    // A layout places them itself.
    table.pick(&["list0000"]);
    table.hand.put_pictures(&all, Spot::Usual);
    table.take_in();
    assert_eq!(table.doc_order("list0000"), table.picked());
    let sizes = table
        .picked()
        .into_iter()
        .map(|id| table.place(&id)[2..].to_vec());
    assert_eq!(sizes.collect::<Vec<_>>(), [[100.0, 25.0], [100.0, 25.0]]);
    // On the page they are as large as they are.
    table.pick(&[]);
    table.hand.put_pictures(&all, Spot::At(700.0, 600.0));
    table.take_in();
    let picked = table.picked();
    assert_eq!(table.place(&picked[0]), [290.0, 550.0, 400.0, 100.0]);
    assert_eq!(table.place(&picked[1]), [710.0, 550.0, 400.0, 100.0]);
    table.hand.put_pictures(&[], Spot::Usual);
    assert_eq!(table.picked(), picked);
}
