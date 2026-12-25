//
//  Zoba
//  words_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for text in an SVG.

#![allow(clippy::unwrap_used, reason = "tests may be blunt")]

use serde_json::{Value as Json, json};

use crate::svg::{
    Letters,
    tests::{inside, looks_near, written},
};

fn words(layers: &[Json]) -> String {
    written(&[], layers, Letters::Words)
}

#[test]
fn letters_are_outlines_that_say_what_they_are() {
    // Skia draws letters a little thinner than the same shapes.
    let svg = looks_near(
        &[],
        &[
            json!({"type": "text", "text": "Rent & bills", "x": 5, "y": 5, "size": 14, "weight": 600}),
            json!({"type": "text", "text": "One two three", "x": 5, "y": 30, "w": 60, "size": 16,
                "textAlign": "center", "underline": true, "fill": "linear-gradient(90deg, #F00, #00F)"}),
            json!({"type": "text", "x": 5, "y": 75, "size": 14, "runs": [
                {"text": "Go "}, {"text": "there", "link": "https://example.com/?a=1&b=2", "fill": "#00F"},
            ]}),
        ],
        45,
    );
    assert!(svg.contains(r#"aria-label="Rent &amp; bills""#));
    assert!(svg.contains(r#"<a href="https://example.com/?a=1&amp;b=2">"#));
    assert_eq!(svg.matches("<path ").count(), 4);
    assert!(!svg.contains("<text"));
}

#[test]
fn emoji_are_pictures() {
    // Those of Windows have a hard black line around them. It is as wide here as
    // there, but a picture between two pixels has a softer edge.
    let most = if cfg!(windows) { 25 } else { 10 };
    let svg = looks_near(
        &[],
        &[json!({"type": "text", "text": "Hi \u{1F44B}", "x": 10, "y": 10, "size": 32})],
        most,
    );
    assert_eq!(svg.matches("<image ").count(), 1);
    assert_eq!(svg.matches("<path ").count(), 1);
}

#[test]
fn words_can_stay_words() {
    let svg = words(&[
        json!({"type": "text", "name": "Title", "text": "Rent", "x": 5, "y": 5, "size": 20, "weight": 600,
        "lineHeight": 1.2, "italic": true, "tracking": -0.4, "underline": true, "strike": true, "fill": "#123456"}),
    ]);
    let line = inside(&svg)[0];
    assert!(line.starts_with(r#"<text id="title" x="0" y=""#), "{line}");
    assert!(
        line.ends_with(
            r##"fill="#123456" font-family="Inter" font-size="20" font-weight="600" letter-spacing="-0.4" font-style="italic" text-decoration="underline line-through" style="white-space:pre" xml:space="preserve" transform="translate(5 5)">Rent</text>"##
        ),
        "{line}"
    );
}

#[test]
fn lines_and_styles_are_parts_of_one_text() {
    let svg = words(&[
        json!({"type": "text", "x": 5, "y": 5, "w": 80, "size": 16, "textAlign": "right", "runs": [
            {"text": "Due on "}, {"text": "Friday the last", "weight": 700, "fill": "#F00"}, {"text": " of the month"},
        ]}),
    ]);
    let line = inside(&svg)[0];
    assert!(
        line.starts_with(r#"<text font-family="Inter" font-size="16" style="white-space:pre""#),
        "{line}"
    );
    let spans: Vec<&str> = line
        .split("</tspan>")
        .filter_map(|part| part.rsplit('>').next())
        .filter(|words| !words.is_empty())
        .collect();
    assert_eq!(spans.join("|"), "Due on|Friday the|last| of the|month");
    assert_eq!(
        line.matches(r##"fill="#F00" font-weight="700""##).count(),
        2
    );
}

#[test]
fn raised_letters_have_a_place_of_their_own() {
    let svg = words(&[
        json!({"type": "text", "size": 20, "lineHeight": 1, "runs": [
            {"text": "E = mc"}, {"text": "2", "size": 12, "raise": 6.5}, {"text": " holds"},
        ]}),
    ]);
    let line = inside(&svg)[0];
    let mut heights = line
        .split(" y=\"")
        .skip(1)
        .map(|part| part.split('"').next().unwrap().parse::<f64>().unwrap());
    let mut next = || heights.next().unwrap();
    let (level, high, last) = (next(), next(), next());
    assert!((level - high - 6.5).abs() < 1e-6, "{line}");
    assert!((level - last).abs() < 1e-6, "{line}");
}

#[test]
fn features_axes_and_several_fills_are_kept() {
    let svg = words(&[
        json!({"type": "text", "text": "12:30", "size": 20, "features": ["tnum", "zero"], "axes": {"opsz": 20},
        "fill": ["#F00", {"paint": "solid", "color": "#00F8", "blend": "multiply"}]}),
    ]);
    let all = inside(&svg);
    assert_eq!(
        all.iter().filter(|line| line.starts_with("<text")).count(),
        2
    );
    let first = all.iter().find(|line| line.starts_with("<text")).unwrap();
    assert!(
        first.contains(r#"style="font-feature-settings:'tnum' 1,'zero' 1;font-variation-settings:'opsz' 20;white-space:pre""#),
        "{first}"
    );
    let second = all.iter().rfind(|line| line.starts_with("<text")).unwrap();
    assert!(
        second.contains(r#"style="mix-blend-mode:multiply;font-feature-settings:"#),
        "{second}"
    );
}

#[test]
fn lines_that_reach_both_sides_say_how_long_they_are() {
    let svg = words(&[
        json!({"type": "text", "text": "Rent is due on Friday this month", "w": 90, "size": 16, "textAlign": "justify"}),
    ]);
    let line = inside(&svg)[0];
    let lines = line.matches("<tspan").count();
    assert!(lines > 2);
    assert_eq!(line.matches("textLength=\"9").count(), lines - 1, "{line}");
}

#[test]
fn words_that_lead_somewhere_can_be_clicked() {
    let svg = words(&[json!({"type": "text", "size": 14, "runs": [
        {"text": "Go "}, {"text": "there", "link": "https://example.com"},
    ]})]);
    assert!(svg.contains(r#"<a href="https://example.com">"#), "{svg}");
    assert!(svg.contains(">there</tspan>"), "{svg}");
}
