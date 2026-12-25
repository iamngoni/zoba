//
//  Zoba
//  style_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for computed styles.

use super::*;
use crate::testing::styles;

#[test]
fn every_style_is_found() {
    assert!(NAMES.is_sorted(), "they are searched by halves");
    let own = styles(&[
        ("color", "rgb(47, 158, 128)"),
        ("padding-left", "12px"),
        ("line-height", "normal"),
        ("border-top-width", "3px"),
        ("border-top-style", "none"),
        ("border-left-width", "2px"),
        ("border-left-style", "solid"),
    ]);
    assert_eq!(own.color("color").unwrap().to_string(), "#2F9E80");
    assert_eq!(own.color("background-color"), None);
    assert!((own.number("line-height")).abs() < 1e-9);
    assert_eq!(own.padding().map(f64::round), [0.0, 0.0, 0.0, 12.0]);
    assert_eq!(own.borders().map(f64::round), [0.0, 0.0, 0.0, 2.0]);
    assert_eq!(Style::default().get("color"), "");
}

#[test]
fn a_box_that_goes_on_in_another_line_is_open_there() {
    let own = styles(&[
        ("border-left-width", "2px"),
        ("border-left-style", "solid"),
        ("padding-left", "6px"),
        ("margin-left", "4px"),
        ("border-top-left-radius", "8px"),
        ("border-bottom-right-radius", "8px"),
        ("padding-right", "6px"),
    ]);
    let open = own.without("left");
    assert_eq!(open.borders().map(f64::round), [0.0; 4]);
    assert_eq!(open.padding().map(f64::round), [0.0, 6.0, 0.0, 0.0]);
    assert_eq!(open.get("margin-left"), "0px");
    assert_eq!(open.get("border-top-left-radius"), "0px");
    assert_eq!(open.get("border-bottom-right-radius"), "8px");
    assert_eq!(
        open.get("border-left-style"),
        "solid",
        "the rest is as it was"
    );
}

#[test]
fn styles_say_how_something_stands() {
    let is = |name: &str, value: &str| styles(&[(name, value)]);
    assert!(is("visibility", "visible").is_seen() && !is("visibility", "hidden").is_seen());
    assert!(is("display", "inline-flex").is_inline() && is("display", "ruby").is_inline());
    assert!(!is("display", "block").is_inline());
    assert!(is("position", "fixed").is_free() && !is("position", "sticky").is_free());
    let cuts = |x, y| styles(&[("overflow-x", x), ("overflow-y", y)]).clips();
    assert!(cuts("hidden", "visible") && cuts("visible", "auto"));
    assert!(!cuts("visible", "visible"));
}
