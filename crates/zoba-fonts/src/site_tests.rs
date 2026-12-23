//
//  Zoba
//  site_tests.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for fetching fonts.

#![allow(clippy::unwrap_used, reason = "tests may be blunt")]

use serde_json::json;

use super::*;
use crate::server::{FONT, Server};

fn names(files: &Json) -> Vec<String> {
    wanted(files).into_iter().map(|(name, _)| name).collect()
}

fn file(name: &str) -> Json {
    json!({"filename": name, "url": "https://example.com/font"})
}

#[test]
fn fonts_of_any_weight_are_preferred() {
    let both = json!([
        file("static/Inter-Bold.ttf"),
        file("Inter-VariableFont_opsz,wght.ttf"),
        file("Inter-Italic-VariableFont_opsz,wght.ttf"),
    ]);
    assert_eq!(
        names(&both),
        [
            "Inter-VariableFont_opsz,wght.ttf",
            "Inter-Italic-VariableFont_opsz,wght.ttf"
        ]
    );
    let plain = json!([file("Poppins-Bold.ttf"), file("Poppins-Regular.otf")]);
    assert_eq!(names(&plain), ["Poppins-Bold.ttf", "Poppins-Regular.otf"]);
}

#[test]
fn only_plain_names_of_fonts_are_taken() {
    let files = json!([
        file("../../../evil.ttf"),
        file("static\\deep.ttf"),
        file("run.sh"),
        file(".hidden.ttf"),
        file("a:b.ttf"),
        file(""),
        {"filename": "no-address.ttf"},
        {"url": "https://example.com/no-name"},
    ]);
    assert_eq!(names(&files), ["evil.ttf", "deep.ttf"]);
    assert_eq!(names(&Json::Null), [] as [String; 0]);
}

#[test]
fn a_family_comes_with_its_licence() {
    let server = Server::start();
    server.offer("Two Words", &["TwoWords-Regular.ttf", "TwoWords-Bold.ttf"]);
    let files = Fetcher::new(server.site()).family("Two Words").unwrap();
    let names: Vec<_> = files.iter().map(|file| &*file.name).collect();
    assert_eq!(
        names,
        ["TwoWords-Regular.ttf", "TwoWords-Bold.ttf", "OFL.txt"]
    );
    assert_eq!(&*files[0].bytes, FONT);
    assert_eq!(&*files[2].bytes, b"Free to use");
}

#[test]
fn answers_without_fonts_are_not_worth_another_try() {
    let server = Server::start();
    let fetcher = Fetcher::new(server.site());
    let is_nothing = |name: &str| matches!(fetcher.family(name), Err(CantFetch::Nothing));
    assert!(is_nothing("Unknown"), "not found");
    server.put("/family?family=Page", 200, b"<html>");
    assert!(is_nothing("Page"));
    server.put("/family?family=Empty", 200, b"{\"manifest\": {}}");
    assert!(is_nothing("Empty"));
}

#[test]
fn without_a_network_it_is_worth_another_try() {
    let server = Server::start();
    let fetcher = Fetcher::new(server.site());
    server.put("/list", 503, b"");
    assert!(matches!(fetcher.list(), Err(CantFetch::Unreachable(_))));
    let nowhere = Fetcher::new(Site {
        list: "http://127.0.0.1:9/list".to_owned(),
        family: "http://127.0.0.1:9/family".to_owned(),
    });
    let error = nowhere.family("Inter").unwrap_err();
    assert!(matches!(error, CantFetch::Unreachable(_)));
    assert!(error.to_string().starts_with("couldn't reach the fonts"));
}

#[test]
fn google_is_asked_by_default() {
    let site = Site::default();
    assert!(site.list.starts_with("https://fonts.google.com/"));
    assert!(site.family.starts_with("https://fonts.google.com/"));
}
