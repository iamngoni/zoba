//
//  Zoba
//  names_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for what layers without a name are called.

use serde_json::json;
use zoba_doc::testing::{PAGE, design, id};

use super::*;

#[test]
fn layers_without_a_name_go_by_what_they_are() {
    let doc = design(&[]);
    let names = |kind: &str| {
        let layer = Layer::new(id("layer000"), id(PAGE), Kind::from_name(kind));
        [name_of(&doc, &layer), mentioned(&doc, &layer)]
    };
    assert_eq!(names("rect"), ["Rectangle", "a rectangle"]);
    assert_eq!(names("ellipse"), ["Ellipse", "an ellipse"]);
    assert_eq!(names("icon"), ["Icon", "an icon"]);
    assert_eq!(names("web"), ["Web page", "a web page"]);
    assert_eq!(names("use"), ["Component", "a component"]);
    assert_eq!(names("hologram"), ["Hologram", "a hologram"]);
}

#[test]
fn a_name_or_its_words_come_first() {
    let doc = design(&[
        json!({"id": "card0000", "type": "frame", "name": "Bills", "component": true}),
        json!({"id": "words000", "type": "text", "text": "Rent is due"}),
        json!({"id": "uses0000", "type": "use", "of": "card0000"}),
    ]);
    let own = |layer: &str| doc.layer(id(layer)).unwrap();
    assert_eq!(name_of(&doc, own("card0000")), "Bills");
    assert_eq!(mentioned(&doc, own("words000")), "Rent is due");
    assert_eq!(name_of(&doc, own("uses0000")), "Bills");
}
