//
//  Zoba
//  text_tests.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for setting text.

#![allow(
    clippy::unwrap_used,
    clippy::needless_pass_by_value,
    reason = "tests may be blunt"
)]

use proptest::prelude::*;
use zoba_doc::{Fill, TextRun};

use super::*;

fn setter() -> Typesetter {
    Typesetter::new(Fonts::default(), TextCache::default())
}

fn plain(text: &str) -> Words {
    Words::plain(text.into(), TextStyle::default())
}

fn runs(parts: &[(&str, TextStyle)]) -> Words {
    Words {
        runs: parts
            .iter()
            .map(|(text, style)| TextRun {
                text: (*text).into(),
                style: Arc::new(style.clone()),
            })
            .collect(),
        ..plain("")
    }
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 0.01
}

const LONG: &str = "The bills list shows what is due this week, who pays, and what is left.";

#[test]
fn text_is_as_big_as_its_glyphs() {
    let mut setter = setter();
    let one = setter.set(&plain("Rent"), None);
    let two = setter.set(&plain("Rent and electricity"), None);
    assert!(one.size.w > 20.0 && one.size.w < two.size.w);
    assert!(near(one.size.h, 19.0), "{:?}", one.size);
    assert!(near(one.size.h, two.size.h));
    assert!(one.size.baseline > 10.0 && one.size.baseline < one.size.h);
    let big = TextStyle {
        size: 32.0,
        ..TextStyle::default()
    };
    let big = setter.set(&Words::plain("Rent".into(), big), None);
    assert!(near(
        f64::from(big.lines[0].width),
        f64::from(one.lines[0].width) * 2.0
    ));
}

#[test]
fn a_box_around_text_is_a_whole_number_of_units_wide() {
    let mut setter = setter();
    for text in ["Rent", "Rent and electricity", "i"] {
        let set = setter.set(&plain(text), None);
        let line = f64::from(set.lines[0].width);
        assert!(near(set.size.w.fract(), 0.0), "{}", set.size.w);
        assert!(set.size.w >= line && set.size.w < line + 1.0);
    }
}

#[test]
fn spaces_at_the_end_make_room_in_text_that_is_as_wide_as_it_likes() {
    let mut setter = setter();
    let mut wide = |text: &str, width| {
        let set = setter.set(&plain(text), width);
        (set.size.w, set.lines.len(), set.lines[0].width)
    };
    let (alone, _, ink) = wide("~/work $", None);
    let (followed, ..) = wide("~/work $ take", None);
    let (command, ..) = wide("take", None);
    let (open, _, same) = wide("~/work $ ", None);
    assert!(open > alone + 2.0, "{open} is wider than {alone}");
    assert!(near(open + command, followed) || (open + command - followed).abs() <= 1.0);
    assert!(
        near(ink.into(), same.into()),
        "its letters end where they did"
    );
    // Every line counts, and nothing else than a space is as wide as one.
    assert!(near(
        wide("a\nmuch longer \nb", None).0,
        wide("much longer ", None).0
    ));
    assert!(wide(" ", None).0 > 2.0);
    assert!(near(wide("\n", None).0, 0.0));
    // In a box they hang over its side, and never break a line.
    assert_eq!(wide("~/work $    ", Some(alone)), (alone, 1, ink));
}

// Elsewhere there is no font to know the numbers of.
#[test]
#[cfg(target_os = "macos")]
fn letters_are_measured_the_way_freetype_scales_them() {
    let wider_at = |size: f32| {
        let style = TextStyle {
            font: "Avenir Next".into(),
            size,
            ..TextStyle::default()
        };
        let text = setter().set(&Words::plain("Rent".into(), style), None);
        f64::from(wider(&text.glyphs[0])) / f64::from(text.lines[0].width)
    };
    // It has 1000 units an em, so 13 is 54525.952 of FreeType's, made 54526.
    assert!((wider_at(13.0) - 0.048 / 54525.952).abs() < 1e-8);
    assert!((wider_at(11.0) + 0.344 / 46137.344).abs() < 1e-8);
}

#[test]
fn every_line_is_a_whole_number_of_units_tall() {
    let height = |size: f32, lines: f32| {
        let style = TextStyle {
            size,
            line_height: Some(lines),
            ..TextStyle::default()
        };
        let text = setter().set(&Words::plain("Rent\nand water".into(), style), None);
        text.size.h / 2.0
    };
    assert!(near(height(11.5, 1.3), 15.0), "14.95 is nearly 15");
    assert!(near(height(10.0, 1.05), 11.0), "half goes up");
    assert!(near(height(16.0, 1.4), 22.0), "22.4 goes down");
}

#[test]
fn empty_text_still_has_a_line() {
    let text = setter().set(&plain(""), None);
    assert!(text.glyphs.is_empty());
    assert!(near(text.size.w, 0.0) && near(text.size.h, 19.0));
    assert_eq!(text.lines.len(), 1);
}

#[test]
fn text_breaks_only_when_it_has_to() {
    let mut setter = setter();
    let words = plain(LONG);
    let whole = setter.set(&words, None);
    assert_eq!(whole.lines.len(), 1);
    let same = setter.set(&words, Some(whole.size.w));
    assert!(
        Arc::ptr_eq(&whole, &same),
        "it fits, so nothing is set again"
    );
    let broken = setter.set(&words, Some(200.0));
    assert!(broken.lines.len() > 2);
    assert!(broken.size.w <= 200.05);
    // A box that hugs broken text doesn't break it again.
    let again = setter.set(&words, Some(broken.size.w));
    assert_eq!(broken.lines, again.lines);
}

#[test]
fn a_new_line_starts_where_the_text_says_so() {
    let text = setter().set(&plain("one\ntwo\n\nfour"), None);
    let bytes: Vec<_> = text.lines.iter().map(|line| line.bytes.clone()).collect();
    assert_eq!(bytes, [0..4, 4..8, 8..9, 9..13]);
    assert!(near(text.size.h, 76.0));
}

#[test]
fn line_height_is_a_multiple_of_the_size() {
    let tall = |lines| TextStyle {
        size: 20.0,
        line_height: Some(lines),
        ..TextStyle::default()
    };
    let mut setter = setter();
    let text = setter.set(&Words::plain("a\nb\nc".into(), tall(1.5)), None);
    assert!(near(text.size.h, 90.0));
    // The extra room goes above and below in equal parts.
    let tight = setter.set(&Words::plain("a".into(), tall(1.0)), None);
    let loose = setter.set(&Words::plain("a".into(), tall(2.0)), None);
    assert!(near(loose.size.baseline - tight.size.baseline, 10.0));
}

#[test]
fn a_colour_change_does_not_set_text_again() {
    let mut setter = setter();
    let one = setter.set(&plain("Rent"), None);
    let red = TextStyle {
        fills: Arc::from([Fill::from(zoba_file::Color::rgb(255, 0, 0))]),
        underline: true,
        ..TextStyle::default()
    };
    let two = setter.set(&Words::plain("Rent".into(), red), None);
    assert!(Arc::ptr_eq(&one, &two));
}

#[test]
fn a_font_that_arrives_sets_text_again() {
    let fonts = Fonts::default();
    let mut setter = Typesetter::new(fonts.clone(), TextCache::default());
    let words = Words::plain(
        "Rent".into(),
        TextStyle {
            font: "Later".into(),
            weight: 900.0,
            ..TextStyle::default()
        },
    );
    let before = setter.set(&words, None);
    assert!(fonts.add(
        "Later",
        &[Arc::from(*include_bytes!("../assets/Inter.ttf"))]
    ));
    let after = setter.set(&words, None);
    assert!(!Arc::ptr_eq(&before, &after));
    assert_eq!(setter.cache.len(), 1, "the old one is gone");
    assert!(!setter.fonts().has("Never") && !setter.cache.is_empty());
}

#[test]
fn threads_share_what_is_set() {
    let (fonts, cache) = (Fonts::default(), TextCache::default());
    let here = Typesetter::new(fonts.clone(), cache.clone()).set(&plain("Rent"), None);
    let there = std::thread::spawn(move || Typesetter::new(fonts, cache).set(&plain("Rent"), None))
        .join()
        .unwrap();
    assert!(Arc::ptr_eq(&here, &there));
}

#[test]
fn the_cache_keeps_what_was_used_last() {
    let cache = TextCache::default();
    let mut setter = Typesetter::new(Fonts::default(), cache.clone());
    for text in ["a", "b", "c", "d"] {
        setter.set(&plain(text), None);
    }
    let first = setter.set(&plain("a"), None);
    let mut shelf = cache.0.lock().unwrap();
    shelf.trim(9);
    assert_eq!(shelf.texts.len(), 4, "there is room");
    shelf.trim(4);
    assert!(shelf.texts.len() < 4);
    drop(shelf);
    assert!(Arc::ptr_eq(&first, &setter.set(&plain("a"), None)));
}

#[test]
fn runs_keep_their_own_style() {
    let bold = TextStyle {
        weight: 700.0,
        ..TextStyle::default()
    };
    let words = runs(&[
        ("Due ", TextStyle::default()),
        ("Fri\u{e9} \u{1f600}", bold.clone()),
        (" at noon", TextStyle::default()),
    ]);
    let text = setter().set(&words, None);
    let styles: Vec<_> = text.glyphs.iter().map(|glyphs| glyphs.run).collect();
    assert!(styles.starts_with(&[0, 1]) && styles.ends_with(&[2]));
    let weight = |run: usize| {
        let glyphs = text.glyphs.iter().find(|glyphs| glyphs.run == run).unwrap();
        *glyphs.font.typeface().font_style().weight()
    };
    assert_eq!((weight(0), weight(1), weight(2)), (400, 700, 400));
    let emoji = text
        .glyphs
        .iter()
        .find(|glyphs| glyphs.starts.first() == Some(&10));
    let name = emoji.unwrap().font.typeface().family_name();
    assert!(name.contains("Emoji"), "{name}");
}

#[test]
fn a_line_limit_ends_in_an_ellipsis() {
    let words = Words {
        lines: Some(2),
        ..plain(LONG)
    };
    let mut setter = setter();
    let text = setter.set(&words, Some(180.0));
    assert_eq!(text.lines.len(), 2);
    let last = text.glyphs.last().unwrap();
    assert_eq!(last.ids.len(), 1, "the ellipsis is one glyph of its own");
    assert!(text.size.w <= 180.05);
    let short = setter.set(&words, None);
    assert_eq!(short.lines.len(), 1, "there is room for all of it");
}

fn frame(w: f32, h: f32, align: TextAlign, v_align: VAlign) -> TextBox {
    TextBox {
        w,
        h,
        align,
        v_align,
    }
}

#[test]
fn alignment_moves_whole_lines() {
    let text = setter().set(&plain("Rent"), None);
    let (w, h) = (text.lines[0].width, px(text.size.h));
    let at = |align, v_align| text.shift(0, frame(w + 100.0, h + 50.0, align, v_align));
    assert_eq!(at(TextAlign::Left, VAlign::Top), Vector::new(0.0, 0.0));
    assert_eq!(
        at(TextAlign::Center, VAlign::Middle),
        Vector::new(50.0, 25.0)
    );
    assert_eq!(
        at(TextAlign::Right, VAlign::Bottom),
        Vector::new(100.0, 50.0)
    );
    let narrow = text.shift(0, frame(1.0, h, TextAlign::Center, VAlign::Top));
    assert_eq!(
        narrow,
        Vector::default(),
        "text too wide starts at the left"
    );
    assert_eq!(
        text.shift(7, frame(9.0, h, TextAlign::Right, VAlign::Top)),
        Vector::default()
    );
}

#[test]
fn justified_lines_reach_both_sides() {
    let words = Words {
        align: TextAlign::Justify,
        ..plain(LONG)
    };
    let mut setter = setter();
    let text = setter.set(&words, Some(200.0));
    let ends: Vec<_> = (0..text.lines.len())
        .map(|line| {
            let glyphs = text.glyphs.iter().filter(|glyphs| glyphs.line == line);
            glyphs.map(|glyphs| glyphs.end).fold(0.0, f32::max)
        })
        .collect();
    let (last, rest) = ends.split_last().unwrap();
    assert!(rest.iter().all(|end| (end - 200.0).abs() < 1.0), "{ends:?}");
    assert!(*last < 190.0, "the last line stays as it is");
    assert_ne!(setter.set(&plain(LONG), Some(200.0)).lines, text.lines);
}

#[test]
fn text_from_the_right_is_set_from_the_right() {
    let mut setter = setter();
    let text = setter.set(&plain("\u{645}\u{631}\u{62d}\u{628}\u{627} 12"), None);
    assert!(text.size.w > 20.0 && text.size.w < 200.0);
    let first = &text.glyphs[0];
    assert!(first.at.iter().all(|at| at.x >= 0.0));
    assert_eq!(direction("12 \u{5d0}"), TextDirection::RTL);
    assert_eq!(direction("Rent \u{5d0}"), TextDirection::LTR);
    assert_eq!(direction("123"), TextDirection::LTR);
}

#[test]
fn features_change_the_glyphs() {
    let with = |feature: &str| TextStyle {
        features: Arc::from([Arc::from(feature)]),
        ..TextStyle::default()
    };
    let mut setter = setter();
    let mut width =
        |text: &str, style: TextStyle| setter.set(&Words::plain(text.into(), style), None).size.w;
    assert!(!near(
        width("111", TextStyle::default()),
        width("888", TextStyle::default())
    ));
    assert!(near(width("111", with("tnum")), width("888", with("tnum"))));
}

#[test]
fn features_are_understood_however_they_are_written() {
    for (text, wanted) in [
        ("tnum", Some(("tnum", 1))),
        (" ss01=2 ", Some(("ss01", 2))),
        ("\"liga\" 0", Some(("liga", 0))),
        ("'liga' off", Some(("liga", 0))),
        ("zero=on", Some(("zero", 1))),
        ("-kern", Some(("kern", 0))),
        ("+kern", Some(("kern", 1))),
        ("toolong", None),
        ("tnum=x", None),
        ("", None),
    ] {
        assert_eq!(font_feature(text), wanted, "{text}");
    }
}

#[test]
fn tracking_spreads_letters() {
    let loose = TextStyle {
        tracking: 5.0,
        ..TextStyle::default()
    };
    let mut setter = setter();
    let tight = setter.set(&plain("Rent"), None);
    let loose = setter.set(&Words::plain("Rent".into(), loose), None);
    assert!(near(loose.size.w, tight.size.w + 20.0), "one after each");
    let first = |text: &SetText| text.glyphs[0].at[0].x;
    assert!(
        (first(&loose) - first(&tight)).abs() < 0.01,
        "both start at the edge"
    );
}

/// Letters that stand this far above their line.
fn raised(size: f32, raise: f32) -> TextStyle {
    TextStyle {
        size,
        raise,
        ..TextStyle::default()
    }
}

/// How far down the letters of each run are drawn.
fn heights(text: &SetText) -> Vec<(usize, f32)> {
    let runs = text.glyphs.iter();
    runs.map(|own| (own.run, own.at[0].y)).collect()
}

#[test]
fn raised_letters_stand_above_their_line() {
    let mut setter = setter();
    let level = setter.set(&plain("E = mc2"), None);
    let line = level.lines[0].baseline;
    let small = raised(9.0, 4.5);
    let power = setter.set(&runs(&[("E = mc", raised(16.0, 0.0)), ("2", small)]), None);
    assert_eq!(heights(&power), [(0, line), (1, line - 4.5)]);
    assert!(near(power.size.h, level.size.h), "there was room for it");
    // A price starts with one that is raised.
    let price = [("$", raised(9.0, 5.0)), ("450", raised(16.0, 0.0))];
    let price = setter.set(&runs(&price), None);
    assert_eq!(heights(&price), [(0, line - 5.0), (1, line)]);
    assert!(near(price.size.baseline, level.size.baseline));
    let under = setter.set(
        &runs(&[("H", raised(16.0, 0.0)), ("2", raised(9.0, -3.0))]),
        None,
    );
    assert_eq!(heights(&under), [(0, line), (1, line + 3.0)]);
}

#[test]
fn a_line_grows_where_raised_letters_have_no_room() {
    let mut setter = setter();
    let level = setter.set(&plain("One 2\nThree"), None);
    let words = [
        ("One ", raised(16.0, 0.0)),
        ("2", raised(16.0, 6.0)),
        ("\nThree", raised(16.0, 0.0)),
    ];
    let high = setter.set(&runs(&words), None);
    let line = |text: &SetText, at: usize| (text.lines[at].height, text.lines[at].baseline);
    let ((was, stood), (is, stands)) = (line(&level, 0), line(&high, 0));
    assert!((is - was - 6.0).abs() < 0.01 && (stands - stood - 6.0).abs() < 0.01);
    assert!((line(&high, 1).0 - line(&level, 1).0).abs() < 0.01);
    assert!(near(high.size.h, level.size.h + 6.0));
}

#[test]
fn letters_that_are_all_raised_move_in_the_room_they_have() {
    let mut setter = setter();
    let level = setter.set(&plain("Pay"), None);
    let high = setter.set(&Words::plain("Pay".into(), raised(16.0, 2.5)), None);
    assert_eq!(level.size, high.size);
    assert_eq!(level.lines, high.lines);
    let down = high.glyphs[0].at[0].y - level.glyphs[0].at[0].y;
    assert!((down + 2.5).abs() < 0.001, "{down}");
}

#[test]
fn an_underline_makes_room_for_letters_that_hang_down() {
    let lined = |text: &str, underline, strike| {
        let style = TextStyle {
            size: 40.0,
            underline,
            strike,
            ..TextStyle::default()
        };
        let words = Words::plain(text.into(), style);
        let set = setter().set(&words, None);
        set.bars(&set.glyphs[0], &words.runs[0].style)
    };
    assert!(lined("gap", false, false).is_empty());
    assert_eq!(lined("hhh", true, false).len(), 1);
    assert!(lined("gap", true, false).len() > 1);
    let both = lined("hhh", true, true);
    assert!(both[0].bottom < both[1].top, "strike is above underline");
    assert!(both.iter().all(|bar| bar.height() > 1.0));
    // Lines go up with the letters they belong to.
    let under = |raise| {
        let style = TextStyle {
            underline: true,
            ..raised(16.0, raise)
        };
        let words = Words::plain("hhh".into(), style.clone());
        let set = setter().set(&words, None);
        set.bars(&set.glyphs[0], &style)[0].top
    };
    assert!((under(0.0) - under(5.0) - 5.0).abs() < 0.001);
}

#[test]
fn text_has_an_outline() {
    let words = Words::plain(
        "Hi \u{1f600}".into(),
        TextStyle {
            underline: true,
            ..TextStyle::default()
        },
    );
    let text = setter().set(&words, None);
    let path = text.path(&words, TextBox::new(&words, 300.0, 100.0));
    assert!(path.bounds().width() > 10.0 && path.bounds().right < 300.0);
}

fn words() -> impl Strategy<Value = Vec<String>> {
    let word = prop_oneof![
        4 => "[a-zA-Z0-9,.]{1,9}",
        1 => Just("\u{e9}t\u{e9}".to_owned()),
        1 => Just("\u{1f600}".to_owned()),
        1 => Just("\n".to_owned()),
        1 => Just("\u{4e2d}\u{6587}".to_owned()),
    ];
    let run = proptest::collection::vec(word, 1..6).prop_map(|words| words.join(" "));
    proptest::collection::vec(run, 1..4)
}

proptest! {
    #![proptest_config(zoba_file::testing::config(96))]

    #[test]
    fn raised_letters_are_exactly_where_they_are_said_to_be(
        parts in proptest::collection::vec(("[a-zA-Z ]{1,6}", 6.0f32..40.0, -20.0f32..20.0), 1..5),
        lines in proptest::option::of(1.0f32..2.0),
        width in proptest::option::of(20.0..300.0),
    ) {
        let styles: Vec<_> = parts
            .iter()
            .map(|(text, size, raise)| (text.as_str(), TextStyle { line_height: lines, ..raised(*size, *raise) }))
            .collect();
        let words = runs(&styles);
        let set = setter().set(&words, width);
        for glyphs in &set.glyphs {
            let stands = set.lines[glyphs.line].baseline - glyphs.at[0].y;
            let wanted = words.runs[glyphs.run].style.raise;
            prop_assert!((stands - wanted).abs() < 0.01, "{stands} is {wanted}");
        }
        for line in &set.lines {
            prop_assert!(near(line.height.fract().into(), 0.0), "{} is whole", line.height);
        }
        // Without them every line is as tall or less.
        let level: Vec<_> = styles
            .iter()
            .map(|(text, style)| (*text, TextStyle { raise: 0.0, ..style.clone() }))
            .collect();
        let level = setter().set(&runs(&level), width);
        prop_assert_eq!(level.lines.len(), set.lines.len());
        prop_assert!(level.size.h <= set.size.h + 1.0, "{} and {}", level.size.h, set.size.h);
        prop_assert!(near(level.size.w, set.size.w));
    }

    #[test]
    fn lines_cover_the_text_and_stay_inside_the_width(texts in words(), width in 60.0..400.0) {
        let parts: Vec<_> = texts
            .iter()
            .enumerate()
            .map(|(at, text)| {
                let weight = if at % 2 == 0 { 400.0 } else { 700.0 };
                (text.as_str(), TextStyle { weight, ..TextStyle::default() })
            })
            .collect();
        let words = runs(&parts);
        let text = setter().set(&words, Some(width));
        for line in &text.lines {
            prop_assert!(f64::from(line.width) <= width + 0.1, "{} in {width}", line.width);
        }
        prop_assert!(near(text.size.w.fract(), 0.0) && text.size.w < width + 1.0);

        // Every byte is in exactly one line, in order.
        let mut end = 0;
        for line in &text.lines {
            prop_assert_eq!(line.bytes.start, end);
            end = line.bytes.end;
        }
        prop_assert_eq!(end, words.text().len());

        // Every glyph belongs to the run its byte is in, and to its line.
        for glyphs in &text.glyphs {
            let before: usize = texts[..glyphs.run].iter().map(String::len).sum();
            let bytes = before..before + texts[glyphs.run].len();
            for start in &glyphs.starts {
                prop_assert!(bytes.contains(start), "{start} in {bytes:?}");
                prop_assert!(text.lines[glyphs.line].bytes.contains(start));
            }
        }
        let tall: f32 = text.lines.iter().map(|line| line.height).sum();
        prop_assert!(near(f64::from(tall), text.size.h));
    }
}
