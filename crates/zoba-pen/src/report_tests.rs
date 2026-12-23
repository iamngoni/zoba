//
//  Zoba
//  report_tests.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for what an import says about itself.

use super::*;

fn said(report: &Report) -> Vec<String> {
    report.notes.iter().map(ToString::to_string).collect()
}

#[test]
fn says_the_same_thing_once() {
    let mut report = Report::default();
    report.note("It is odd", "Card");
    report.note("It is odd", "Row");
    report.note("It is odd", "Card");
    report.note("It is new", "");
    assert_eq!(said(&report), ["It is odd (on Card, Row)", "It is new"]);
    report.note("It is odd", "Title");
    report.note("It is odd", "Footer");
    assert_eq!(
        said(&report)[0],
        "It is odd (on 5 layers, such as Card, Row, Title)"
    );
}

#[test]
fn says_what_it_is_about() {
    let mut report = Report::default();
    report.variable("It is odd", "accent");
    report.note("It is odd", "Card");
    for photo in 0..5 {
        let from = format!("https://example.com/{}{photo}?w=1080&q=80", "a".repeat(60));
        report.missing(&from, "it is on the web");
    }
    report.missing("logo.png", "it isn't there");
    let said = said(&report);
    assert_eq!(said[0], "It is odd (accent)");
    assert_eq!(said[1], "It is odd (on Card)");
    let photos = &said[2];
    assert!(
        photos.starts_with("A file couldn't be brought in: it is on the web (5 files, such as")
    );
    assert!(photos.contains("aaa…") && !photos.contains("w=1080"));
    assert_eq!(
        said[3],
        "A file couldn't be brought in: it isn't there (logo.png)"
    );
}

#[test]
fn an_address_loses_its_tail() {
    assert_eq!(short("photos/a.png"), "photos/a.png");
    assert_eq!(short("https://a.b/c?d=e"), "https://a.b/c…");
    assert_eq!(short(&"é".repeat(80)).chars().count(), LONGEST + 1);
}
