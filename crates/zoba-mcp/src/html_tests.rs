//
//  Zoba
//  html_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for HTML that becomes layers.

use std::fs;

use serde_json::json;
use zoba_doc::testing::map;
use zoba_web::Site;

use super::*;
use crate::testing::{Office, png};

fn text_of(written: &Written) -> String {
    fs::read_to_string(&written.path).unwrap()
}

fn written(html: &str) -> Written {
    Written::new(html, Path::new("/my project"), None).unwrap()
}

#[test]
fn a_window_is_as_large_as_somebody_says() {
    let window = |keys: Json| {
        let mut keys = map(&keys);
        let window = Window::take(&mut keys)?;
        let screen = window.screen();
        Ok::<_, String>((screen.w, screen.h, screen.is_touched, Json::Object(keys)))
    };
    let rest = json!({"x": 4});
    assert_eq!(window(json!({"x": 4})), Ok((1440, 900, false, rest)));
    for (keys, w, h, is_touched) in [
        (json!({"w": 402}), 402, 874, false),
        (json!({"width": 800}), 800, 1194, false),
        (json!({"w": 1200}), 1200, 900, false),
        (json!({"w": 402, "h": 300}), 402, 300, false),
        (json!({"device": "phone"}), 402, 874, true),
        (json!({"device": "Tablet", "w": 700}), 700, 1194, true),
    ] {
        assert_eq!(
            window(keys.clone()),
            Ok((w, h, is_touched, json!({}))),
            "{keys}"
        );
    }
    // That is about the layer.
    let own = json!({"w": "fill", "h": "hug"});
    assert_eq!(window(own.clone()), Ok((1440, 900, false, own)));
    assert!(window(json!({"w": 0})).unwrap_err().contains("above zero"));
    let why = window(json!({"device": "watch"})).unwrap_err();
    assert!(
        why.starts_with("`device` is one of desktop, tablet,"),
        "{why}"
    );
    assert!(why.ends_with("not `\"watch\"`"), "{why}");
}

#[test]
fn a_piece_gets_a_page_around_it() {
    let own = written("<div className=\"card\">Ä</div>");
    assert!(own.is_piece && !own.has_tailwind);
    assert!(own.address().starts_with("file:///") && own.address().ends_with(".html"));
    let text = text_of(&own);
    assert!(
        text.contains("<base href=\"file:///my%20project/\">"),
        "{text}"
    );
    assert!(text.contains("width:max-content"), "{text}");
    assert!(
        text.contains("<body><div class=\"card\">Ä</div></body>"),
        "{text}"
    );
    let wide = Written::new("<p>Hi</p>", Path::new("/a"), Some(300.0)).unwrap();
    assert!(text_of(&wide).contains("width:auto"));
    let path = own.path.to_path_buf();
    drop(own);
    assert!(!path.exists());
}

#[test]
fn a_whole_page_stays_as_it_is() {
    let base = "<base href=\"file:///my%20project/\"><meta name=\"viewport\" \
                content=\"width=device-width\">";
    let set = "<meta charset=\"utf-8\">";
    for (html, is) in [
        (
            "<!DOCTYPE html><html><HEAD lang=a><title>A</title>",
            format!("<!DOCTYPE html><html><HEAD lang=a>{set}{base}<title>A</title>"),
        ),
        ("<html><body>B", format!("<html>{set}{base}<body>B")),
        ("<!doctype html>C", format!("<!doctype html>{set}{base}C")),
        ("<body>D", format!("{set}{base}<body>D")),
        (
            "<head><meta charset=latin1><base href=/x><meta name=viewport>E",
            "<head><meta charset=latin1><base href=/x><meta name=viewport>E".to_owned(),
        ),
    ] {
        let own = written(html);
        assert!(!own.is_piece);
        assert_eq!(text_of(&own), is);
    }
}

#[test]
fn tailwind_is_known_by_its_classes() {
    for (html, wants) in [
        ("<div class='flex items-center bg-slate-900/50'>", true),
        ("<div class=\"md:text-xl hover:bg-red-500\">", true),
        ("<b class='text-sm'><i class='font-semibold'>", true),
        // Others have such names too, and one alone may be anybody's.
        ("<div class='text-sm'>", false),
        (
            "<div class='row mt-3 text-center bg-primary shadow'>",
            false,
        ),
        ("<div class=card>", false),
        (
            "<style>.items-center{}</style><p class='items-center text-sm'>",
            false,
        ),
        (
            "<script src='https://cdn.tailwindcss.com'></script><p class='items-center text-sm'>",
            false,
        ),
        (
            "<link rel=\"stylesheet\" href=a.css><p class='items-center text-sm'>",
            false,
        ),
        ("<p class='bg-black-hole bg--500 text-9'>", false),
    ] {
        assert_eq!(wants_tailwind(html), wants, "{html}");
    }
    let own = written("<p class='items-center text-sm'>");
    assert!(own.has_tailwind && text_of(&own).contains(TAILWIND));
}

#[test]
fn html_becomes_layers_wherever_it_is_from() {
    let office = Office::new();
    let folder = office.at("");
    let html = |from: &str, w: Option<f64>| {
        let window = Window {
            w,
            ..Window::default()
        };
        office.desk.html(from, &folder, window)
    };
    fs::write(office.at("photo.png"), png(40, 20)).unwrap();
    let piece = html(
        "<div style='padding:10px;background:#123456'><img src=photo.png style='display:block'>",
        None,
    );
    let piece = piece.unwrap();
    assert_eq!(
        (
            &piece.layer["w"],
            &piece.layer["padding"],
            &piece.layer["fill"]
        ),
        (&json!(60), &json!(10), &json!("#123456"))
    );
    assert_eq!((piece.assets.len(), piece.notes.len()), (1, 0));
    let page = "<!doctype html><title>Bills</title><body style='margin:0'><p>Rent</p>";
    fs::write(office.at("bills.html"), page).unwrap();
    let file = html("bills.html", Some(402.0)).unwrap();
    assert_eq!(
        (&file.layer["w"], &file.layer["name"]),
        (&json!(402), &json!("Bills"))
    );
    let phone = |from: &str| {
        let window = Window {
            device: Some(Device::Phone),
            ..Window::default()
        };
        let own = office.desk.html(from, &folder, window).unwrap();
        (own.layer["w"].clone(), own.notes.len())
    };
    assert_eq!(phone(page), (json!(402), 0));
    assert_eq!(phone("bills.html"), (json!(980), 1));
    let site = Site::new(&[]);
    site.send("/gone", 404, "text/html", page.as_bytes());
    let gone = html(&site.at("/gone"), None).unwrap();
    assert_eq!(gone.layer["w"], 1440);
    assert_eq!(
        gone.notes,
        ["The server answered 404, so this may not be the page"]
    );
    assert_eq!(
        html("the bills", None).unwrap_err(),
        "`the bills` is neither HTML nor a file or an address that has some"
    );
    let why = html("nothing.html", None).unwrap_err();
    assert!(
        why.contains("nothing.html can't be opened: there is no such file"),
        "{why}"
    );
    let empty = html("<p></p>", None).unwrap_err();
    assert_eq!(empty, "The HTML shows nothing that could become a layer");
}
