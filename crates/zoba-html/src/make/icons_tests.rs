//
//  Zoba
//  icons_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for finding icons in pages.

use super::*;
use crate::testing::{element, gallery, text};

const CHECK: &str = r#"<svg viewBox="0 0 24 24" fill="none" stroke="rgb(45, 107, 255)" stroke-width="2"><title>Done</title><path d="M20 6 9 17l-5-5"></path></svg>"#;

fn with(attributes: &[(&str, &str)]) -> Element {
    let mut own = element("svg", [0.0, 0.0, 24.0, 24.0], &[]);
    own.attributes = attributes
        .iter()
        .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
        .collect();
    own
}

#[test]
fn an_icon_is_known_by_its_outline() {
    let own = known(&with(&[]), CHECK).unwrap();
    assert_eq!(
        json!(own),
        json!({"type": "icon", "pack": "lucide", "icon": "check", "fill": "#2D6BFF"})
    );
    let thin = known(&with(&[]), &CHECK.replace("width=\"2\"", "width=\"1px\"")).unwrap();
    assert!(thin["weight"].as_f64().unwrap() < 300.0, "{thin:?}");
    for (from, to) in [
        // Parts of its own colour, or anything but outlines, are no icon.
        ("<path", "<path fill=\"red\""),
        ("<path", "<circle r=\"2\"></circle><path"),
        ("M20 6", "M20 7"),
        ("stroke=\"rgb(45, 107, 255)\"", "stroke=\"url(#a)\""),
    ] {
        assert_eq!(known(&with(&[]), &CHECK.replace(from, to)), None, "{to}");
    }
}

#[test]
fn an_icon_is_known_by_what_the_page_calls_it() {
    let drawn = CHECK.replace("M20 6 9 17l-5-5", "M1 1h2");
    let named = |name: &str, value: &str| known(&with(&[(name, value)]), &drawn);
    let is = |own: Option<JsonMap>| own.map(|own| (own["pack"].clone(), own["icon"].clone()));
    let lucide = Some((json!("lucide"), json!("check")));
    assert_eq!(is(named("data-icon", "lucide:check")), lucide);
    assert_eq!(
        is(named("class", "size-4 lucide lucide-check text-sm")),
        lucide
    );
    let phosphor = is(named("data-icon", "ph:heart-fill")).unwrap();
    assert_eq!(phosphor.0, "phosphor");
    for (name, value) in [
        ("data-icon", "lucide:no-such-icon"),
        ("data-icon", "other:check"),
        ("data-icon", "check"),
        ("class", "text-lucide"),
    ] {
        assert_eq!(named(name, value), None, "{value}");
    }
    let said = with(&[("data-icon", "ph:heart"), ("data-weight", "300")]);
    let own = known(
        &said,
        "<svg fill=\"#e08a66\"><path d=\"M1 1h2\"></path></svg>",
    )
    .unwrap();
    assert_eq!(
        (&own["weight"], &own["fill"]),
        (&json!(300), &json!("#E08A66"))
    );
    // One that says nothing about its colour is black.
    let own = known(&said, "<svg><path d=\"M1 1h2\"></path></svg>").unwrap();
    assert_eq!(own["fill"], "#000000");
}

#[test]
fn an_icon_can_be_a_word_in_a_font_of_icons() {
    let own = |family: &str, words: &str| {
        let styles = [
            ("font-family", family),
            ("font-weight", "300"),
            ("color", "rgb(224, 138, 102)"),
        ];
        let mut own = element("span", [0.0, 0.0, 24.0, 24.0], &styles);
        own.kids = vec![text(words, [0.0, 0.0, 24.0, 24.0], &[])];
        lettered(&own)
    };
    let home = own("\"Material Symbols Rounded\", sans-serif", " home ").unwrap();
    assert_eq!(
        json!(home),
        json!({"type": "icon", "pack": "material-rounded", "icon": "home", "weight": 300, "fill": "#E08A66"})
    );
    let pack = |family: &str| own(family, "home").map(|own| own["pack"].clone());
    assert_eq!(
        pack("Material Icons").unwrap(),
        pack("Material Symbols Outlined").unwrap()
    );
    assert_eq!(pack("Material Icons Sharp").unwrap(), "material-sharp");
    assert_eq!(pack("Arial"), None);
    assert_eq!(own("Material Icons", "no such icon"), None);
    let empty = element("span", [0.0; 4], &[("font-family", "Material Icons")]);
    assert_eq!(lettered(&empty), None);
}

#[test]
fn signs_are_known_by_the_classes_of_their_fonts() {
    let own = |classes: &str, is_glyph: bool| {
        let mut own = element(
            "i",
            [0.0, 0.0, 24.0, 24.0],
            &[("color", "rgb(224, 138, 102)")],
        );
        own.attributes = vec![("class".to_owned(), classes.to_owned())];
        if is_glyph {
            own.extra.shown = Shown::Glyph;
        }
        lettered(&own).map(|own| json!([own["pack"], own["icon"], own.get("weight")]))
    };
    for (classes, is) in [
        ("ph ph-house", json!(["phosphor", "house", null])),
        ("big ph-house ph-bold", json!(["phosphor", "house", 700])),
        (
            "ph-thin ph-arrow-right",
            json!(["phosphor", "arrow-right", 100]),
        ),
        ("ph-fill ph-house", json!(["phosphor", "house-fill", null])),
        (
            "ph-duotone ph-house",
            json!(["phosphor", "house-duotone", null]),
        ),
        ("lucide lucide-check", json!(["lucide", "check", null])),
    ] {
        assert_eq!(own(classes, true), Some(is), "{classes}");
        assert_eq!(own(classes, false), None, "{classes} has other letters");
    }
    for classes in ["", "ph", "ph-bold", "ph-no-such-icon", "fa fa-house"] {
        assert_eq!(own(classes, true), None, "{classes}");
    }
}

#[test]
fn icons_of_a_page_stay_icons() {
    gallery("icons", |own| {
        for name in ["Drawn", "Thin", "Told", "Masked"] {
            let is = own.at(name);
            assert_eq!(
                (&is["type"], &is["icon"]),
                (&json!("icon"), &json!("check")),
                "{name}"
            );
        }
        assert_eq!(own.at("Masked")["fill"], "#E08A66");
        assert!(own.at("Thin")["weight"].as_f64().unwrap() < 400.0);
        // A drawing takes the colour that is seen through it.
        let logo = own.at("Logo");
        assert_eq!(logo["opacity"], 0.6);
        assert!(!logo.to_string().contains("#17231F"), "{logo}");
        assert_eq!(own.at("Boxed")["children"][0]["type"], "icon");
        assert_eq!(own.at("Both")["children"].as_array().unwrap().len(), 2);
        // One of too many parts stays a picture.
        assert_eq!(own.at("Many")["fill"]["paint"], "image");
        assert!(!own.names().contains(&"None".to_owned()));
        assert!(own.at("Photo").to_string().contains("asset"));
    });
}
