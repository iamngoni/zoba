//
//  Zoba
//  tool_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for the tools and what they put on a page.

use zoba_doc::{At, Document, Draft};
use zoba_file::AssetData;

use super::*;
use crate::{Spot, testing::Table};

const DRAWING: &[u8] = b"<svg viewBox=\"0 0 400 100\"/>";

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
fn other_words_stay_when_a_picture_is_renamed() {
    let mut layer = json!({"fill": ["logo-1", {"asset": "logo-1"}], "text": "my logo-1", "w": 5});
    rename(&mut layer, "logo-1", "logo-1-2");
    assert_eq!(
        layer,
        json!({"fill": ["logo-1-2", {"asset": "logo-1-2"}], "text": "my logo-1", "w": 5})
    );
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
