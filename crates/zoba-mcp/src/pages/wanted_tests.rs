//
//  Zoba
//  wanted_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for what web layers say about their pages.

use serde_json::{Value as Json, json};
use zoba_view::Views;

use super::*;
use crate::testing::{Office, STUDIO};

/// What a layer wants, in a folder.
fn wanted(layer: &Json) -> Option<Wanted> {
    let office = Office::new();
    let doc = office
        .add("home.zob", std::slice::from_ref(layer))
        .now()
        .doc;
    let page = doc.pages()[0].id;
    let view = Views::new(&STUDIO).of(&doc);
    let top = view.page(page).remove(0);
    Wanted::of(&top.node, Some(Path::new("/project")))
}

fn web(more: &Json) -> Json {
    let mut own = json!({"type": "web", "url": "example.com", "w": 400, "h": 300});
    for (key, value) in more.as_object().unwrap() {
        own[key] = value.clone();
    }
    own
}

#[test]
fn a_layer_says_where_its_page_is_and_how_large() {
    let own = wanted(&web(&json!({"scroll": [0, 120]}))).unwrap();
    assert_eq!(own.address, "https://example.com");
    assert_eq!(own.scroll, (0.0, 120.0));
    let plain = Screen {
        w: 400,
        h: 300,
        ..Screen::default()
    };
    assert_eq!(own.screen, plain);
    // Zoomed out, there is more room for the page.
    let half = wanted(&web(&json!({"zoom": 0.5, "device": "phone"}))).unwrap();
    assert_eq!((half.screen.w, half.screen.h), (800, 600));
    assert!(half.screen.is_touched);
    let natural = json!({"type": "web", "url": "localhost:3000", "device": "tablet"});
    let natural = wanted(&natural).unwrap();
    assert_eq!((natural.screen.w, natural.screen.h), (834, 1194));
    assert_eq!(natural.address, "http://localhost:3000");
    // Very long ones aren't as sharp.
    let long = wanted(&web(&json!({"w": 2000, "h": 8000}))).unwrap();
    assert!((long.screen.density - 1.0).abs() < 0.01);
}

#[test]
fn only_pages_can_be_wanted() {
    for (url, address) in [
        ("https://zoba.dev/a?b", Some("https://zoba.dev/a?b")),
        ("HTTP://zoba.dev", Some("HTTP://zoba.dev")),
        ("data:text/html,Hi", Some("data:text/html,Hi")),
        ("./page.html", Some("file:///project/page.html")),
        ("javascript:alert(1)", None),
        ("chrome://settings", None),
        ("about:blank", None),
        ("view-source:https://a.b", None),
        ("the pricing page", None),
        ("", None),
    ] {
        let own = wanted(&web(&json!({"url": url})));
        assert_eq!(own.map(|own| own.address).as_deref(), address, "{url}");
    }
    assert_eq!(wanted(&json!({"type": "rect", "w": 10, "h": 10})), None);
    assert_eq!(screen((0.4, 100.0), Device::Desktop, false), None);
    assert_eq!(screen((f64::NAN, 100.0), Device::Desktop, false), None);
}
