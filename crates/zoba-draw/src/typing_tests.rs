//
//  Zoba
//  typing_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use std::sync::Arc;

use proptest::{prelude::*, test_runner::RngSeed};
use zoba_doc::{TextRun, TextStyle};
use zoba_file::{TextAlign, VAlign};

use super::*;
use crate::{Fonts, NoSource, TextCache, Typesetter};

fn words(text: &str) -> Words {
    let style = TextStyle {
        size: 20.0,
        ..TextStyle::default()
    };
    Words::plain(text.into(), style)
}

fn set(words: &Words, width: Option<f64>) -> Arc<SetText> {
    Typesetter::new(Fonts::new(NoSource), TextCache::default()).set(words, width)
}

const WIDE: (f64, f64) = (400.0, 100.0);

/// How far across each place of a text is.
fn across(text: &str, width: Option<f64>) -> Vec<f64> {
    let words = words(text);
    let set = set(&words, width);
    text.grapheme_indices(true)
        .map(|(at, _)| at)
        .chain([text.len()])
        .map(|at| set.caret(&words, WIDE, at, false).x)
        .collect()
}

#[test]
fn the_caret_goes_from_letter_to_letter() {
    let places = across("Zoba", None);
    assert_eq!(places.len(), 5);
    assert_eq!(places[0], 0.0);
    assert!(places.is_sorted_by(|a, b| b - a > 5.0), "{places:?}");
    let whole = set(&words("Zoba"), None).size.w;
    assert!((places[4] - whole).abs() <= 1.0);
}

#[test]
fn spaces_at_the_end_count() {
    let places = across("a  ", None);
    assert!(places.is_sorted_by(|a, b| b - a > 3.0), "{places:?}");
}

#[test]
fn an_empty_text_has_one_place() {
    let words = words("");
    let set = set(&words, None);
    let caret = set.caret(&words, WIDE, 0, false);
    assert_eq!((caret.line, caret.x, caret.top), (0, 0.0, 0.0));
    assert!(caret.height > 20.0);
    assert_eq!(set.place_at(&words, WIDE, (50.0, 50.0)), (0, false));
    assert_eq!(set.marked(&words, WIDE, 0..0), []);
}

#[test]
fn a_break_starts_a_line() {
    let words = words("one\n\ntwo\n");
    let set = set(&words, None);
    assert_eq!(set.lines.len(), 4);
    let line = |place| set.caret(&words, WIDE, place, false).line;
    assert_eq!(
        [line(0), line(3), line(4), line(5), line(8), line(9)],
        [0, 0, 1, 2, 2, 3]
    );
    let tall = set.lines[0].height;
    let last = set.caret(&words, WIDE, 9, false);
    assert_eq!((last.x, last.top), (0.0, f64::from(tall * 3.0)));
    assert_eq!(set.ends(&words, 0), 0..3);
    assert_eq!(set.ends(&words, 1), 4..4);
    // Breaks that are selected show as well.
    let marked = set.marked(&words, WIDE, 0..9);
    assert_eq!(marked.len(), 3);
    assert!(marked[1].w > 0.0 && marked[1].w < 10.0);
    assert!(marked[0].w > marked[1].w);
}

#[test]
fn the_end_of_a_line_is_the_start_of_the_next() {
    let words = words("Somebody pays for this");
    let set = set(&words, Some(100.0));
    assert!(set.lines.len() > 1);
    let place = set.lines[1].bytes.start;
    let start = set.caret(&words, WIDE, place, false);
    let end = set.caret(&words, WIDE, place, true);
    assert_eq!((start.line, start.x), (1, 0.0));
    assert_eq!(end.line, 0);
    assert!(end.x > 50.0);
    // Clicking there says which of the two is meant.
    assert_eq!(set.place_at(&words, WIDE, (300.0, 5.0)), (place, true));
    let below = f64::from(set.lines[1].top) + 5.0;
    assert_eq!(set.place_at(&words, WIDE, (0.0, below)), (place, false));
    assert_eq!(set.line_of(0, true), 0);
}

#[test]
fn alignment_moves_the_caret() {
    let mut words = words("Hi");
    words.align = TextAlign::Center;
    words.v_align = VAlign::Bottom;
    let set = set(&words, None);
    let start = set.caret(&words, WIDE, 0, false);
    let end = set.caret(&words, WIDE, 2, false);
    let middle = f64::midpoint(start.x, end.x);
    assert!((middle - 200.0).abs() < 1.0);
    assert!((start.top + start.height - 100.0).abs() < 0.01);
    assert_eq!(set.place_at(&words, WIDE, (190.0, 95.0)), (0, false));
    assert_eq!(set.place_at(&words, WIDE, (390.0, 95.0)), (2, false));
    assert_eq!(set.place_in_line(&words, WIDE, 0, 390.0), (2, false));
}

#[test]
fn what_people_see_as_one_stays_one() {
    // A family, a flag, and a letter with a mark of its own.
    for text in ["👨‍👩‍👧‍👦", "🇿🇼", "e\u{301}"] {
        let whole = format!("a{text}b");
        let places = across(&whole, None);
        assert_eq!(places.len(), 4, "{text}");
        assert!(
            places.is_sorted_by(|a, b| b - a > 3.0),
            "{text}: {places:?}"
        );
        let words = words(&whole);
        let marked = set(&words, None).marked(&words, WIDE, 1..1 + text.len());
        assert_eq!(marked.len(), 1, "{text}: {marked:?}");
        // Windows puts families together from people who stand close.
        assert!((marked[0].x - places[1]).abs() < 0.5, "{text}: {marked:?}");
        assert!((marked[0].right() - places[2]).abs() < 0.01);
    }
}

#[test]
fn parts_that_lie_over_each_other_have_one_box() {
    let of = |from: f64, to: f64| Rect::new(from, 0.0, to - from, 27.0);
    let joined = |all: &[Rect]| {
        let mut boxes = Vec::new();
        for own in all {
            join(&mut boxes, *own);
        }
        boxes
    };
    // The two parts of a family on Windows 11.
    let family = joined(&[of(15.38, 24.95), of(15.1, 36.29)]);
    assert_eq!(family, [of(15.1, 36.29)]);
    // One inside the other, and one that touches the last from its left.
    assert_eq!(joined(&[of(5.0, 30.0), of(8.0, 9.0)]), [of(5.0, 30.0)]);
    assert_eq!(joined(&[of(20.0, 30.0), of(10.0, 20.0)]), [of(10.0, 30.0)]);
    // Words between that aren't selected keep two apart, and so do lines.
    assert_eq!(joined(&[of(0.0, 5.0), of(8.0, 9.0)]).len(), 2);
    let next = Rect::new(0.0, 27.0, 9.0, 27.0);
    assert_eq!(joined(&[of(0.0, 5.0), next]).len(), 2);
}

#[test]
fn letters_drawn_as_one_share_its_width() {
    let mut own = words("office");
    let mut style = (*own.runs[0].style).clone();
    // The Mac's Helvetica draws fi as one.
    style.font = "Hoefler Text".into();
    own.runs[0].style = style.into();
    let set = set(&own, None);
    let places: Vec<f64> = (0..=6)
        .map(|at| set.caret(&own, WIDE, at, false).x)
        .collect();
    assert!(places.is_sorted_by(|a, b| b - a > 1.0), "{places:?}");
}

#[test]
fn some_text_is_read_from_right_to_left() {
    let text = "שלום";
    let own = words(text);
    let set = set(&own, None);
    let places = across(text, None);
    assert!(places.is_sorted_by(|a, b| a - b > 3.0), "{places:?}");
    assert_eq!(set.place_at(&own, WIDE, (0.0, 5.0)).0, text.len());
    let marked = set.marked(&own, WIDE, 0..2);
    assert_eq!(marked.len(), 1);
    assert!((marked[0].right() - places[0]).abs() < 0.01);
    assert!((marked[0].x - places[1]).abs() < 0.01);
}

#[test]
fn styles_dont_split_what_is_selected() {
    let style = |weight: f32| TextStyle {
        size: 20.0,
        weight,
        ..TextStyle::default()
    };
    let run = |text: &str, weight| TextRun {
        text: text.into(),
        style: style(weight).into(),
    };
    let mut own = words("");
    own.runs = vec![run("Rent ", 400.0), run("is due", 700.0)];
    let set = set(&own, None);
    let marked = set.marked(&own, WIDE, 2..8);
    assert_eq!(marked.len(), 1, "{marked:?}");
    let caret = |place| set.caret(&own, WIDE, place, false).x;
    assert!((marked[0].x - caret(2)).abs() < 0.01);
    assert!((marked[0].right() - caret(8)).abs() < 0.01);
}

fn any_text() -> impl Strategy<Value = String> {
    let piece = prop::sample::select(vec![
        "Zoba",
        " ",
        "  ",
        "\n",
        "pays",
        "é",
        "👩‍🚀",
        "שלום",
        "fi",
        "1,200",
        "—",
        "a",
    ]);
    prop::collection::vec(piece, 0..14).prop_map(|pieces| pieces.concat())
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 200,
        rng_seed: RngSeed::Fixed(24),
        ..ProptestConfig::default()
    })]

    /// Clicking where the caret is leads back to where it was.
    #[test]
    fn a_click_on_the_caret_leaves_it_there(
        text in any_text(),
        width in prop::option::of(30.0_f64..300.0),
        align in prop::sample::select(vec![TextAlign::Left, TextAlign::Center, TextAlign::Right]),
    ) {
        let mut own = words(&text);
        own.align = align;
        let set = set(&own, width);
        let size = (width.unwrap_or(set.size.w), set.size.h);
        for (at, line) in set.lines.iter().enumerate() {
            prop_assert!(text.is_char_boundary(line.bytes.start));
            let ends = set.ends(&own, at);
            prop_assert!(ends.start <= ends.end);
        }
        for place in text.grapheme_indices(true).map(|(at, _)| at).chain([text.len()]) {
            let caret = set.caret(&own, size, place, false);
            let middle = caret.top + caret.height / 2.0;
            let (again, leans) = set.place_at(&own, size, (caret.x, middle));
            // Another place may be just as far across, where text that is
            // read the other way begins or ends.
            let other = set.caret(&own, size, again, leans);
            prop_assert!((other.x - caret.x).abs() < 0.01, "{place} became {again}");
            prop_assert_eq!(other.line, caret.line);
        }
        let all: f64 = set.marked(&own, size, 0..text.len()).iter().map(|own| own.w).sum();
        prop_assert!(all >= 0.0 && all.is_finite());
    }
}
