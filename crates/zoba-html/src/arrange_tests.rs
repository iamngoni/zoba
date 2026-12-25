//
//  Zoba
//  arrange_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for finding the layouts behind the places of things. That everything
//! comes out where it was is tested with [`crate::settle`].

use std::fmt::Write as _;

use proptest::prelude::*;
use zoba_file::testing::config;

use super::*;

/// Something with a name that can be seen.
fn own(name: &str, [x, y, w, h]: [f64; 4]) -> Piece {
    let mut own = Piece {
        rect: Rect::new(x, y, w, h),
        what: What::Layer,
        hint: Hint {
            w: Side::Is,
            h: Side::Is,
            ..Hint::default()
        },
        paint: i64::from(name.as_bytes()[0]),
        ..Piece::default()
    };
    own.about = name.to_owned();
    own.set("fill", "#C8562F");
    own
}

fn frame([x, y, w, h]: [f64; 4], hint: Hint, kids: Vec<Piece>) -> Piece {
    Piece {
        rect: Rect::new(x, y, w, h),
        what: What::Holds(kids),
        hint,
        ..Piece::default()
    }
}

/// A frame of a size that it is given.
fn given(flow: Flow) -> Hint {
    Hint {
        flow,
        w: Side::Is,
        h: Side::Is,
        ..Hint::default()
    }
}

fn row(justify: Justify) -> Flow {
    Flow::Row {
        wraps: false,
        justify,
    }
}

/// A layout in a few words, such as `row 8 center [a b]`.
fn said(own: &Layer) -> String {
    let Some(plan) = &own.plan else {
        return format!("{}{}", own.about, if own.is_free { "!" } else { "" });
    };
    let mut to = match &plan.way {
        Way::Free => "free".to_owned(),
        Way::Row => "row".to_owned(),
        Way::Column => "column".to_owned(),
        Way::Grid(columns) => format!("grid {}", columns.len()),
    };
    if plan.gap.1 != 0.0 && own.kids.len() > 1 {
        write!(to, " {}", plan.gap.1).unwrap();
    }
    if plan.justify != Justify::Start {
        write!(to, " {:?}", plan.justify).unwrap();
    }
    if plan.align != Align::Start {
        write!(to, " +{:?}", plan.align).unwrap();
    }
    if plan.wraps {
        to.push_str(" wraps");
    }
    if plan.padding.iter().any(|own| *own != 0.0) {
        let padding = serde_json::json!(plan.padding.map(crate::piece::number));
        write!(to, " {padding}").unwrap();
    }
    let kids: Vec<String> = own.kids.iter().map(said).collect();
    format!("{to} [{}]", kids.join(" ")).to_lowercase()
}

fn plan_of(rect: [f64; 4], hint: Hint, kids: &[(&str, [f64; 4])]) -> String {
    let kids = kids.iter().map(|(name, rect)| own(name, *rect));
    said(&arrange(frame(rect, hint, kids.collect())))
}

/// What it is, its frame, what is in that, and what it should become.
type Case<'a> = (&'a str, [f64; 4], Hint, &'a [(&'a str, [f64; 4])], &'a str);

#[test]
fn boxes_become_what_a_person_would_draw() {
    let start = || given(row(Justify::Start));
    let many: &[Case<'_>] = &[
        (
            "beside each other",
            [0.0, 0.0, 136.0, 20.0],
            start(),
            &[
                ("a", [0.0, 0.0, 40.0, 20.0]),
                ("b", [48.0, 0.0, 40.0, 20.0]),
                ("c", [96.0, 0.0, 40.0, 20.0]),
            ],
            "row 8 +center [a b c]",
        ),
        (
            "a title with its line, and a button below",
            [0.0, 0.0, 200.0, 98.0],
            given(Flow::Block),
            &[
                ("a", [0.0, 0.0, 90.0, 20.0]),
                ("b", [0.0, 24.0, 150.0, 20.0]),
                ("c", [0.0, 68.0, 80.0, 30.0]),
            ],
            "column 24 [column 4 [a b] c]",
        ),
        (
            "a sign at the left, and links at the right",
            [0.0, 0.0, 600.0, 40.0],
            given(row(Justify::Between)),
            &[
                ("a", [16.0, 10.0, 60.0, 20.0]),
                ("b", [460.0, 10.0, 50.0, 20.0]),
                ("c", [526.0, 10.0, 58.0, 20.0]),
            ],
            "row between +center [0,16,0,16] [a row 16 +center [b c]]",
        ),
        (
            "in the middle",
            [0.0, 0.0, 300.0, 200.0],
            Hint {
                align: Some(Align::Center),
                ..given(Flow::Column {
                    justify: Justify::Center,
                })
            },
            &[
                ("a", [100.0, 70.0, 100.0, 20.0]),
                ("b", [120.0, 100.0, 60.0, 30.0]),
            ],
            "column 10 center +center [a b]",
        ),
        (
            "at the end",
            [0.0, 0.0, 300.0, 40.0],
            given(row(Justify::End)),
            &[
                ("a", [180.0, 10.0, 50.0, 20.0]),
                ("b", [240.0, 10.0, 60.0, 20.0]),
            ],
            "row 10 end +center [a b]",
        ),
        (
            "two and two",
            [0.0, 0.0, 90.0, 50.0],
            given(Flow::Block),
            &[
                ("a", [0.0, 0.0, 40.0, 20.0]),
                ("b", [50.0, 0.0, 40.0, 20.0]),
                ("c", [0.0, 30.0, 40.0, 20.0]),
                ("d", [50.0, 30.0, 40.0, 20.0]),
            ],
            "column 10 [row 10 +center [a b] row 10 +center [c d]]",
        ),
        (
            "tags that wrap",
            [0.0, 0.0, 100.0, 50.0],
            given(Flow::Row {
                wraps: true,
                justify: Justify::Start,
            }),
            &[
                ("a", [0.0, 0.0, 40.0, 20.0]),
                ("b", [48.0, 0.0, 50.0, 20.0]),
                ("c", [0.0, 30.0, 70.0, 20.0]),
            ],
            "row 8 +center wraps [a b c]",
        ),
        (
            "faces that lie over each other",
            [0.0, 0.0, 80.0, 32.0],
            start(),
            &[
                ("a", [0.0, 0.0, 32.0, 32.0]),
                ("b", [24.0, 0.0, 32.0, 32.0]),
                ("c", [48.0, 0.0, 32.0, 32.0]),
            ],
            "row -8 +center [a b c]",
        ),
        (
            "a label over a picture",
            [0.0, 0.0, 200.0, 200.0],
            given(Flow::Block),
            &[
                ("a", [0.0, 0.0, 200.0, 200.0]),
                ("b", [20.0, 160.0, 60.0, 20.0]),
            ],
            "free [a b]",
        ),
    ];
    for (name, rect, hint, kids, wanted) in many {
        assert_eq!(plan_of(*rect, hint.clone(), kids), *wanted, "{name}");
    }
}

#[test]
fn grids_have_everything_in_the_next_free_columns() {
    let hint = |columns: usize| {
        let columns = vec![(Track::Share(1.0), 40.0); columns];
        given(Flow::Grid { columns, gap: 10.0 })
    };
    let six: Vec<(&str, [f64; 4])> = ["a", "b", "c", "d", "e"]
        .into_iter()
        .enumerate()
        .map(|(at, name)| {
            let x = [0.0, 50.0, 100.0][at % 3];
            let y = [0.0, 30.0][at / 3];
            (name, [x, y, 40.0, 20.0])
        })
        .collect();
    let rect = [0.0, 0.0, 140.0, 50.0];
    assert_eq!(plan_of(rect, hint(3), &six), "grid 3 10 [a b c d e]");
    // One that takes two columns, and one that isn't where the grid would put
    // it.
    let mut wide = own("a", [0.0, 0.0, 90.0, 20.0]);
    wide.hint.span = (2, 1);
    let rest = own("b", [100.0, 0.0, 40.0, 20.0]);
    let all = said(&arrange(frame(rect, hint(3), vec![wide, rest])));
    assert_eq!(all, "grid 3 10 [a b]");
    let skips = [
        ("a", [0.0, 0.0, 40.0, 20.0]),
        ("b", [100.0, 0.0, 40.0, 20.0]),
    ];
    assert_eq!(plan_of(rect, hint(3), &skips), "row between [a b]");
}

#[test]
fn what_fills_its_room_further_inside_gets_the_space_beside_it() {
    let text = |name: &str, [x, y, w, h]: [f64; 4]| {
        let mut own = own(name, [x, y, w, h]);
        own.hint = Hint {
            w: Side::Fill,
            ..Hint::default()
        };
        own
    };
    let kids = vec![
        text("a", [0.0, 0.0, 200.0, 20.0]),
        text("b", [16.0, 30.0, 168.0, 20.0]),
    ];
    let own = arrange(frame([0.0, 0.0, 200.0, 50.0], given(Flow::Block), kids));
    assert_eq!(said(&own), "column 10 [a column [0,16,0,16] [b]]");
}

/// So many lines of text, all of them as high as this.
fn text(name: &str, [x, y, w, h]: [f64; 4], count: usize, size: f64) -> Piece {
    #[expect(clippy::cast_precision_loss, reason = "a few lines")]
    let high = h / count as f64 / size;
    let run = serde_json::json!({
        "text": vec!["Word"; count].join("\n"), "size": size, "lineHeight": high,
    });
    Piece {
        rect: Rect::new(x, y, w, h),
        what: What::Text(Words {
            runs: run.as_object().cloned().into_iter().collect(),
            width: w,
            ..Words::default()
        }),
        about: name.to_owned(),
        ..Piece::default()
    }
}

#[test]
fn what_is_long_goes_on_from_its_top() {
    let beside = |hint: Hint, low: Piece| {
        let kids = vec![own("a", [0.0, 0.0, 40.0, 320.0]), low];
        said(&arrange(frame([0.0, 0.0, 200.0, 320.0], hint, kids)))
    };
    let flex = || given(row(Justify::Start));
    let long = || text("b", [60.0, 20.0, 140.0, 300.0], 15, 16.0);
    let is = "row 20 [a column [20,0,0,0] [b]]";
    assert_eq!(beside(flex(), long()), is);
    // What nobody sees of it has that space inside.
    let two = |hint: Hint| {
        let kids = vec![
            text("b", [60.0, 20.0, 140.0, 20.0], 1, 16.0),
            text("c", [60.0, 40.0, 140.0, 280.0], 14, 16.0),
        ];
        frame([60.0, 20.0, 140.0, 300.0], hint, kids)
    };
    let is = "row 20 [a column [20,0,0,0] [b c]]";
    assert_eq!(beside(flex(), two(Hint::default())), is);
    // The browser was told that it stands at the end, and so does this.
    let told = Hint {
        align: Some(Align::End),
        ..flex()
    };
    assert_eq!(beside(told, long()), "row 20 +end [a b]");
    // One line isn't long, and stands at the end when that is where it is.
    let line = || text("b", [60.0, 300.0, 140.0, 20.0], 1, 16.0);
    assert_eq!(beside(flex(), line()), "row 20 +end [a b]");
    // What isn't as high as it is because of its lines goes by its top too,
    // when it was made as high as the rest.
    let mut card = own("b", [60.0, 20.0, 140.0, 300.0]);
    card.hint.h = Side::Fill;
    let is = "row 20 +center [a column [20,0,0,0] [b]]";
    assert_eq!(beside(flex(), card), is);
}

#[test]
fn a_long_text_at_the_end_of_something_has_space_above_it() {
    let hint = given(Flow::Block);
    let one = |own: Piece| {
        said(&arrange(frame(
            [0.0, 0.0, 200.0, 400.0],
            hint.clone(),
            vec![own],
        )))
    };
    let long = text("a", [0.0, 100.0, 200.0, 300.0], 15, 16.0);
    assert_eq!(one(long), "column [100,0,0,0] [a]");
    let line = text("a", [0.0, 380.0, 200.0, 20.0], 1, 16.0);
    assert_eq!(one(line), "column end [a]");
}

#[test]
fn words_are_on_one_line_when_their_letters_are() {
    let price = |y: f64| {
        let kids = vec![
            text("a", [0.0, 0.0, 60.0, 48.0], 1, 40.0),
            text("b", [68.0, y, 60.0, 18.0], 1, 15.0),
        ];
        said(&arrange(frame(
            [0.0, 0.0, 128.0, 48.0],
            given(Flow::Block),
            kids,
        )))
    };
    // Letters of 40 stand 14 below the middle of their line, and those of 15
    // about 5.
    assert_eq!(price(23.75), "row 8 +baseline [a b]");
    assert_eq!(price(6.0), "row 8 [a column [6,0,0,0] [b]]");
}

#[test]
fn one_line_of_a_grid_is_a_row() {
    let grid = |all: Vec<(Track, f64)>| {
        given(Flow::Grid {
            columns: all,
            gap: 20.0,
        })
    };
    let kids = [
        ("a", [0.0, 0.0, 40.0, 100.0]),
        ("b", [60.0, 0.0, 140.0, 100.0]),
    ];
    let rect = [0.0, 0.0, 200.0, 100.0];
    let bar = grid(vec![(Track::Is(40.0), 40.0), (Track::Share(1.0), 140.0)]);
    assert_eq!(plan_of(rect, bar, &kids), "row 20 +center [a b]");
    // Two that share the room do that in any width.
    let shared = grid(vec![(Track::Share(1.0), 40.0), (Track::Share(3.5), 140.0)]);
    assert_eq!(plan_of(rect, shared, &kids), "grid 2 20 [a b]");
}

#[test]
fn what_is_told_about_a_line_counts_for_no_other() {
    // They were put below each other at the end, and are beside each other.
    let hint = Hint {
        align: Some(Align::End),
        ..given(Flow::Column {
            justify: Justify::Start,
        })
    };
    let kids = [
        ("a", [0.0, 0.0, 40.0, 40.0]),
        ("b", [60.0, 0.0, 40.0, 40.0]),
    ];
    let all = plan_of([0.0, 0.0, 100.0, 40.0], hint, &kids);
    assert_eq!(all, "row 20 +center [a b]");
}

#[test]
fn what_lies_beside_something_does_not_follow_it() {
    let kids = [
        ("a", [0.0, 0.0, 40.0, 100.0]),
        ("b", [60.0, 50.0, 40.0, 100.0]),
    ];
    let all = plan_of([0.0, 0.0, 100.0, 150.0], given(Flow::Block), &kids);
    assert!(all.starts_with("row 20 "), "{all}");
    // Faces lie over each other, and go on as they do.
    let kids = [
        ("a", [0.0, 0.0, 40.0, 40.0]),
        ("b", [30.0, 0.0, 40.0, 40.0]),
        ("c", [60.0, 0.0, 40.0, 40.0]),
    ];
    let all = plan_of([0.0, 0.0, 100.0, 40.0], given(row(Justify::Start)), &kids);
    assert_eq!(all, "row -10 +center [a b c]");
}

#[test]
fn turned_things_keep_the_room_they_had() {
    let mut turned = own("b", [48.0, 0.0, 40.0, 20.0]);
    turned.set("rotate", 45);
    let kids = vec![own("a", [0.0, 0.0, 40.0, 20.0]), turned];
    let all = arrange(frame(
        [0.0, 0.0, 88.0, 20.0],
        given(row(Justify::Start)),
        kids,
    ));
    assert_eq!(said(&all), "row 8 +center [a free [b]]");
    // Half a turn needs no more room than none.
    let mut half = own("b", [48.0, 0.0, 40.0, 20.0]);
    half.set("rotate", 180);
    let kids = vec![own("a", [0.0, 0.0, 40.0, 20.0]), half];
    let all = arrange(frame(
        [0.0, 0.0, 88.0, 20.0],
        given(row(Justify::Start)),
        kids,
    ));
    assert_eq!(said(&all), "row 8 +center [a b]");
}

#[test]
fn a_bar_that_stays_on_top_stands_outside_of_the_page() {
    let mut bar = own("z", [0.0, 0.0, 400.0, 50.0]);
    bar.is_free = true;
    let kids = vec![
        bar,
        own("a", [0.0, 0.0, 400.0, 300.0]),
        own("b", [0.0, 300.0, 400.0, 300.0]),
    ];
    let all = arrange(frame([0.0, 0.0, 400.0, 600.0], given(Flow::Block), kids));
    // It is painted last.
    assert_eq!(said(&all), "column [a b z!]");
    // One that is in line with the others can't be when it lies over one that
    // comes later.
    let kids = vec![
        own("z", [0.0, 0.0, 400.0, 50.0]),
        own("a", [0.0, 46.0, 400.0, 300.0]),
    ];
    let all = arrange(frame([0.0, 0.0, 400.0, 346.0], given(Flow::Block), kids));
    assert_eq!(said(&all), "column end [a z!]");
}

#[test]
fn something_between_two_others_stays_there() {
    // `b` lies over `a` and under `c`, and those two are one group.
    let kids = [
        ("a", [60.0, 60.0, 100.0, 17.0]),
        ("b", [140.0, 27.0, 31.0, 49.0]),
        ("c", [24.0, 0.0, 120.0, 40.0]),
        ("d", [0.0, 0.0, 4.0, 4.0]),
    ];
    let all = plan_of([0.0, 0.0, 200.0, 100.0], given(Flow::Block), &kids);
    let at = |name: char| all.find(&format!("{name}")).unwrap();
    let inside = all.split_once('[').unwrap().1;
    let order: String = inside
        .chars()
        .filter(|own| matches!(own, 'a'..='d'))
        .collect();
    assert!(at('[') > 0 && order.contains("abc"), "{all}");
}

proptest! {
    #![proptest_config(config(256))]

    #[test]
    fn lengths_change_less_than_anybody_sees(own in -200.0..200.0_f64, times in 1..12_usize) {
        let nice = nice(own, times, SLIGHT);
        #[expect(clippy::cast_precision_loss, reason = "a few")]
        let all = (nice - own).abs() * times as f64;
        prop_assert!(all <= SLIGHT + 1e-9 || (nice - own).abs() <= 0.005 + 1e-9);
    }

    #[test]
    fn even_rows_are_rows(count in 2..8_usize, w in 4..80_u32, h in 4..40_u32, gap in 0..60_u32) {
        let (w, h, gap) = (f64::from(w), f64::from(h), f64::from(gap));
        #[expect(clippy::cast_precision_loss, reason = "a few")]
        let kids = (0..count).map(|at| own("a", [(w + gap) * at as f64, 0.0, w, h]));
        #[expect(clippy::cast_precision_loss, reason = "a few")]
        let wide = (w + gap).mul_add(count as f64, -gap);
        let hint = Hint { flow: row(Justify::Start), ..Hint::default() };
        let all = arrange(frame([0.0, 0.0, wide, h], hint, kids.collect()));
        let plan = all.plan.unwrap();
        prop_assert_eq!((plan.way, plan.gap.1, plan.padding), (Way::Row, gap, [0.0; 4]));
        prop_assert_eq!(all.kids.len(), count);
    }
}
