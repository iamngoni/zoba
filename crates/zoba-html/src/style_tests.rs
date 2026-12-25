//
//  Zoba
//  style_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for computed styles.

use super::*;

/// Styles where only these say something.
pub(crate) fn styles(own: &[(&str, &str)]) -> Style {
    Style::new(NAMES.map(|name| {
        let found = own.iter().find(|(one, _)| *one == name);
        found.map_or("", |(_, value)| value).into()
    }))
}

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
