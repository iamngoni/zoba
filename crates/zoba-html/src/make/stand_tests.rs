//
//  Zoba
//  stand_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for how letters stand in their lines.

use super::*;
use crate::testing::{gallery, near, turned, words};

/// Lines from one place to another, with letters this high. None is empty.
fn standing(rows: &[Option<[f64; 3]>]) -> Standing {
    let row = |[top, bottom, ink]: [f64; 3]| Row {
        top,
        bottom,
        ink,
        raised: Vec::new(),
    };
    Standing {
        heights: HashMap::new(),
        rows: rows.iter().map(|own| own.map(row)).collect(),
    }
}

#[test]
fn lines_that_follow_each_other_are_one_text() {
    let own = standing(&[
        Some([0.0, 24.0, 18.0]),
        Some([24.0, 48.0, 18.0]),
        Some([72.0, 96.0, 18.0]),
        Some([100.0, 124.0, 18.0]),
    ]);
    assert_eq!(own.together(0, |_| true), 2, "the third is too far down");
    assert_eq!(own.together(0, |at| at != 1), 1, "the second is another");
    assert_eq!(own.together(2, |_| true), 1);
    assert_eq!(own.together(9, |_| true), 1);
    assert_eq!(own.span(0, 2), Some((0.0, 48.0)));
    assert_eq!(own.span(3, 1), Some((100.0, 124.0)));
    assert_eq!(own.span(4, 1), None);
}

#[test]
fn an_empty_line_is_as_high_as_the_others() {
    let own = standing(&[Some([0.0, 24.0, 18.0]), None, Some([48.0, 72.0, 18.0])]);
    assert_eq!(own.together(0, |_| true), 3);
    assert_eq!(standing(&[None]).together(0, |_| true), 1);
}

#[test]
fn lines_in_other_letters_may_be_a_little_off() {
    let with = |ink: f64| standing(&[Some([0.0, 24.0, 18.0]), Some([27.0, 51.0, ink])]);
    assert_eq!(with(18.0).together(0, |_| true), 1);
    assert_eq!(with(21.0).together(0, |_| true), 2);
}

#[test]
fn powers_and_notes_stand_where_they_did() {
    let own = turned(
        "<p style='margin:20px'>Ten m<sup>2</sup> of H<sub>2</sub>O, and <span
           style='position:relative;top:-4px'>higher</span></p>",
    );
    let all = own.all(&|own| words(own).starts_with("Ten m"));
    let runs = all[0]["runs"].as_array().unwrap();
    let raised = |text: &str| {
        let run = runs.iter().find(|own| own["text"] == text);
        run.unwrap_or_else(|| panic!("no {text} in {runs:?}"))["raise"]
            .as_f64()
            .unwrap_or(0.0)
    };
    assert!(raised("2") > 0.0);
    assert!(near(raised("higher"), 4.0), "{}", raised("higher"));
    let low = runs.iter().filter(|own| own["text"] == "2").nth(1).unwrap();
    assert!(low["raise"].as_f64().unwrap() < 0.0);
    own.is_like("powers", 0.01);
}

#[test]
fn letters_that_need_more_room_make_all_lines_higher() {
    // No style says how high lines are, and another font stands in.
    let own = turned(
        "<p style='margin:20px;width:200px;font-family:Arial;line-height:normal'>日本語の文字は高いです。日本語の文字は高いです。日本語の文字は高いです。</p>",
    );
    assert!(own.layers.is_same);
    own.is_like("higher", 0.04);
}

#[test]
fn a_line_is_as_high_as_what_it_stands_in() {
    gallery("setting", |own| assert!(own.layers.is_same));
}
