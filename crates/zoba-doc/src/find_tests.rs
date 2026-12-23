//
//  Zoba
//  find_tests.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use serde_json::json;
use zoba_file::IdMaker;

use super::*;
use crate::testing::{PAGE, design, path};

fn shop() -> Document {
    let doc = design(&[
        json!({"id": "r0w00001", "type": "frame", "name": "Bill row", "component": true, "layout": "row", "props": {"label": "Label"}, "children": [
            {"id": "ic0n0001", "type": "icon", "name": "Icon", "icon": "house"},
            {"id": "lab00001", "type": "text", "name": "Label", "text": "Rent", "fill": "$ink"},
        ]}),
        json!({"id": "l1st0001", "type": "frame", "name": "Bills", "children": [
            {"id": "use00001", "type": "use", "of": "Bill row"},
            {"id": "use00002", "type": "use", "name": "Water", "of": "Bill row", "set": {"label": "Water"}},
            {"id": "t1tle001", "type": "text", "name": "Title", "text": "Bills due", "size": 20},
            {"id": "t1tle002", "type": "text", "text": ["bills ", {"text": "paid", "weight": 700}]},
        ]}),
        json!({"id": "p1cture1", "type": "rect", "name": "bills", "fill": [{"paint": "image", "asset": "cat-123456"}, "$ink"]}),
    ]);
    let mut draft = Draft::with_ids(&doc, IdMaker::seeded(1));
    let page = draft.add_page("Second", None);
    draft
        .insert_json(
            &page.into(),
            crate::At::End,
            &json!({"id": "0ther001", "type": "ellipse", "name": "Dot"}),
        )
        .expect("an ellipse");
    draft.finish().0
}

fn find(json: &Json) -> String {
    let mut draft = Draft::new(&shop());
    let found = draft
        .find_all(&json)
        .unwrap_or_else(|error| panic!("{json}: {error}"));
    found
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(" ")
}

#[test]
fn names_that_fit_best_win() {
    assert_eq!(find(&json!("Bills")), "l1st0001");
    assert_eq!(find(&json!("BILLS")), "l1st0001 p1cture1");
    assert_eq!(
        find(&json!("bill")),
        "r0w00001 l1st0001 use00001 t1tle002 p1cture1",
        "a layer without a name goes by its component or its words"
    );
    assert_eq!(find(&json!("/^bill/")), "t1tle002 p1cture1");
    assert_eq!(
        find(&json!({"regex": "^BILL", "flags": "i"})),
        "r0w00001 l1st0001 use00001 t1tle002 p1cture1"
    );
    assert_eq!(find(&json!({"name": "/row$/i"})), "r0w00001 use00001");
    assert_eq!(find(&json!("nothing like it")), "");
}

#[test]
fn finds_by_what_a_layer_is_and_says() {
    assert_eq!(find(&json!({"type": "text"})), "lab00001 t1tle001 t1tle002");
    assert_eq!(
        find(&json!({"type": ["ellipse", "icon"]})),
        "ic0n0001 0ther001"
    );
    assert_eq!(find(&json!({"type": "circle"})), "0ther001");
    assert_eq!(find(&json!({"text": "BILLS"})), "t1tle001 t1tle002");
    assert_eq!(find(&json!({"text": "bills paid"})), "t1tle002");
    assert_eq!(find(&json!({"text": "Title"})), "", "a name isn't text");
    assert_eq!(find(&json!({"component": true})), "r0w00001");
    assert_eq!(
        find(&json!({"component": false, "type": "frame"})),
        "l1st0001"
    );
    assert_eq!(find(&json!({"of": "Bill row"})), "use00001 use00002");
    assert_eq!(find(&json!({"type": "text", "limit": 1})), "lab00001");
}

#[test]
fn finds_by_what_a_layer_uses() {
    assert_eq!(find(&json!({"var": "$ink"})), "lab00001 p1cture1");
    assert_eq!(find(&json!({"asset": "cat-123456"})), "p1cture1");
    assert_eq!(find(&json!({"asset": "cat-123456", "var": "accent"})), "");
    assert_eq!(find(&json!({"fill": "$ink"})), "lab00001");
    assert_eq!(find(&json!({"fontSize": "20px"})), "t1tle001");
    assert_eq!(
        find(&json!({"type": "text", "fill": null})),
        "t1tle001 t1tle002"
    );
    assert_eq!(find(&json!({"icon": "house"})), "ic0n0001");
}

#[test]
fn looks_only_where_it_is_told() {
    assert_eq!(find(&json!({"in": "Second"})), "0ther001");
    assert_eq!(
        find(&json!({"type": "text", "in": "Bills"})),
        "t1tle001 t1tle002"
    );
    assert_eq!(
        find(&json!({"in": "Water"})),
        "use00002/ic0n0001 use00002/lab00001",
        "in a use, its parts are searched"
    );
    assert_eq!(
        find(&json!({"in": "Water", "text": "water"})),
        "use00002/lab00001"
    );
    assert_eq!(find(&json!({"in": "use00002/lab00001"})), "");
}

#[test]
fn says_what_it_cannot_look_for() {
    let error = |json: Json| {
        Draft::new(&shop())
            .find_all(&json)
            .expect_err("it can't be read")
            .what
    };
    assert_eq!(
        error(json!({"colour": "red"})),
        "`colour` isn't something to look for"
    );
    assert_eq!(
        error(json!({"nmae": "Bills"})),
        "`nmae` isn't something to look for. Did you mean `name`?"
    );
    assert_eq!(error(json!({"type": "buton"})), "there is no type `buton`");
    assert!(error(json!("/(/")).starts_with("the pattern /(/ can't be used"));
    assert!(error(json!({"id": "k3Pw9xQa"})).contains("use the ID itself"));
    for wrong in [
        json!(4),
        json!({"name": 4}),
        json!({"text": 4}),
        json!({"component": "yes"}),
        json!({"of": 4}),
        json!({"of": "Nope"}),
        json!({"var": 4}),
        json!({"asset": 4}),
        json!({"in": 4}),
        json!({"in": "Nope"}),
        json!({"limit": "all"}),
        json!({"type": 4}),
        json!({"w": "wide"}),
    ] {
        assert!(Draft::new(&shop()).find_all(&wrong).is_err(), "{wrong}");
    }
}

#[test]
fn a_query_can_be_made_in_code() {
    let doc = shop();
    let query = Query {
        kinds: vec![Kind::Use],
        within: Some(path(PAGE)),
        ..Query::default()
    };
    assert_eq!(doc.search(&query), [path("use00001"), path("use00002")]);
}
