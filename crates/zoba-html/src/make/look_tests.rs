//
//  Zoba
//  look_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for how boxes look.

use super::*;
use crate::testing::{gallery, styles, turned};

#[test]
fn filters_are_functions() {
    assert_eq!(
        functions("blur(4px) drop-shadow(rgba(0, 0, 0, 0.5) 0px 2px 4px)"),
        [
            ("blur", "4px"),
            ("drop-shadow", "rgba(0, 0, 0, 0.5) 0px 2px 4px")
        ]
    );
    assert_eq!(functions("none"), []);
}

#[test]
fn a_sharp_shadow_around_a_box_is_a_border() {
    let all = |text: &str| {
        let all = css::shadows(text).unwrap();
        all.into_iter()
            .filter_map(|own| shadow(own, 2.0))
            .collect::<Vec<_>>()
    };
    let one = |text: &str| all(text).remove(0);
    assert_eq!(
        ring(&one("rgb(0, 0, 255) 0px 0px 0px 3px")),
        Some(json!({"paint": "#0000FF", "width": 6, "align": "outside"})),
        "as large as it is seen"
    );
    assert_eq!(
        ring(&one("rgb(0, 0, 255) 0px 0px 0px 1px inset")).unwrap()["align"],
        "inside"
    );
    for own in [
        "rgb(0, 0, 255) 0px 1px 0px 3px",
        "rgb(0, 0, 255) 0px 0px 2px 3px",
        "rgb(0, 0, 255) 0px 0px 0px 0px",
        "rgb(0, 0, 255) 0px 0px 0px 40px",
    ] {
        assert_eq!(ring(&one(own)), None, "{own}");
    }
    assert!(all("rgba(0, 0, 0, 0) 0px 4px 8px 0px").is_empty());
}

#[test]
fn letters_have_shadows_and_edges() {
    let own = styles(&[
        ("text-shadow", "rgba(0, 0, 0, 0.5) 0px 2px 4px"),
        ("-webkit-text-stroke-width", "1.5px"),
        ("-webkit-text-stroke-color", "rgb(23, 35, 31)"),
    ]);
    let shadows = text_shadows(&own, 1.0);
    assert_eq!(
        (&shadows[0]["y"], &shadows[0]["blur"]),
        (&json!(2), &json!(4))
    );
    assert_eq!(outline(&own, 2.0).unwrap()["width"], 3);
    assert_eq!(outline(&styles(&[]), 1.0), None);
}

#[test]
fn boxes_have_effects() {
    gallery("shadows", |own| {
        let boxes = own.all(&|own| own["name"] == "Box");
        assert_eq!(boxes[2]["effects"].as_array().unwrap().len(), 2);
        assert_eq!(boxes[3]["effects"][0]["inner"], true);
        assert_eq!(boxes[4]["stroke"]["align"], "outside", "a ring");
        // A box that shows nothing itself casts a shadow all the same.
        assert_eq!(boxes[7]["fill"], "#00000000");
        assert_eq!(boxes[8]["effects"][0]["blur"], 16, "twice what CSS says");
        assert_eq!(boxes[9]["opacity"], 0.4);
        assert_eq!(
            boxes[10]["effects"][0],
            json!({"effect": "blur", "radius": 6})
        );
        assert_eq!(boxes[11]["effects"][0]["effect"], "backdrop-blur");
    });
}

#[test]
fn nothing_mixes_with_the_paper_under_a_page() {
    let page = |body: &str| {
        turned(&format!(
            "{body}<p id=over style=\"mix-blend-mode:plus-lighter;opacity:.5;filter:opacity(.5)\">Words</p>\
             <p id=odd style=\"filter:url(#none) blur(0)\">More</p>"
        ))
    };
    let own = page("");
    assert_eq!(own.at("Over")["blend"], Json::Null);
    assert_eq!(own.at("Over")["opacity"], 0.25);
    assert_eq!(own.layers.notes, ["the filter `url`"]);
    let own = page("<style>body{background:#224}</style>");
    assert_eq!(own.at("Over")["blend"], "linear-dodge");
}
