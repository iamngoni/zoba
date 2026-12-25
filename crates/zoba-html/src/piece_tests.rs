//
//  Zoba
//  piece_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for the parts of a page before they are layers.

use proptest::prelude::*;
use zoba_file::testing::config;

use super::*;

fn piece([x, y, w, h]: [f64; 4], kids: Vec<Piece>) -> Piece {
    Piece {
        rect: Rect::new(x, y, w, h),
        what: if kids.is_empty() {
            What::Box
        } else {
            What::Holds(kids)
        },
        ..Piece::default()
    }
}

fn painted(rect: [f64; 4], kids: Vec<Piece>) -> Piece {
    let mut own = piece(rect, kids);
    own.set("fill", "#C8562F");
    own
}

/// How many boxes are in each other.
fn deep(own: &Piece) -> usize {
    1 + own.kids().iter().map(deep).max().unwrap_or(0)
}

#[test]
fn boxes_that_nobody_sees_go() {
    let empty = piece([0.0, 0.0, 10.0, 10.0], vec![]);
    assert!(tidy(empty.clone(), &Flow::Block).is_none());
    let leaf = painted([10.0, 10.0, 20.0, 20.0], vec![]);
    // Three around one thing are none, where that stands in a column.
    let many = piece(
        [0.0, 0.0, 100.0, 40.0],
        vec![piece([5.0, 5.0, 60.0, 30.0], vec![leaf.clone(), empty])],
    );
    let own = tidy(many.clone(), &Flow::Block).unwrap();
    assert_eq!((deep(&own), own.rect), (1, leaf.rect));
    // In a row a box may be what makes the room.
    let row = Flow::Row {
        wraps: false,
        justify: Justify::Start,
    };
    assert_eq!(
        tidy(many, &row).unwrap().rect.w.to_bits(),
        100.0_f64.to_bits()
    );
}

#[test]
fn a_box_in_a_box_gives_its_room_to_the_other() {
    let leaf = |x: f64| painted([x, 20.0, 20.0, 20.0], vec![]);
    let mut inner = piece([10.0, 10.0, 80.0, 40.0], vec![leaf(20.0), leaf(50.0)]);
    inner.hint.padding = [10.0; 4];
    inner.hint.flow = Flow::Row {
        wraps: false,
        justify: Justify::Center,
    };
    inner.about = "div.inner".to_owned();
    inner.name = Name::new("Actions", 40);
    let card = painted([0.0, 0.0, 100.0, 60.0], vec![inner.clone()]);
    let own = tidy(card, &Flow::Block).unwrap();
    assert_eq!((deep(&own), own.kids().len()), (2, 2));
    assert_eq!((&*own.name.words, &*own.about), ("Actions", "div.inner"));
    assert_eq!(own.hint.padding, [20.0; 4]);
    assert_eq!(own.hint.flow, inner.hint.flow);
}

#[test]
fn what_is_left_in_a_box_of_a_given_height_is_no_space_of_its_own() {
    let leaf = |x: f64| painted([x, 10.0, 20.0, 20.0], vec![]);
    let own = |h: Side| {
        let inner = piece([10.0, 10.0, 80.0, 20.0], vec![leaf(10.0), leaf(40.0)]);
        let mut card = painted([0.0, 0.0, 100.0, 300.0], vec![inner]);
        card.hint.h = h;
        card.hint.padding = [10.0; 4];
        tidy(card, &Flow::Block).unwrap().hint.padding
    };
    for h in [Side::Is, Side::Fill] {
        assert_eq!(own(h), [10.0; 4]);
    }
    assert_eq!(own(Side::Hug), [10.0, 10.0, 270.0, 10.0]);
}

#[test]
fn a_box_that_hides_nothing_hides_nothing() {
    let clips = |rect: [f64; 4], radius: Json| {
        let mut own = painted(
            [0.0, 0.0, 100.0, 100.0],
            vec![
                painted(rect, vec![]),
                painted([40.0, 40.0, 2.0, 2.0], vec![]),
            ],
        );
        own.clips = true;
        own.set("radius", radius);
        tidy(own, &Flow::Block).unwrap().clips
    };
    assert!(!clips([20.0, 20.0, 40.0, 40.0], json!(12)));
    assert!(clips([20.0, 20.0, 90.0, 40.0], json!(0)), "it sticks out");
    assert!(
        clips([0.0, 0.0, 100.0, 40.0], json!(12)),
        "it has corners there"
    );
    assert!(clips([0.0, 60.0, 100.0, 40.0], json!([0, 0, 12, 12])));
    assert!(!clips([0.0, 0.0, 100.0, 40.0], json!(0)));
}

#[test]
fn sections_stand_right_in_their_page() {
    let section = |y: f64| painted([0.0, y, 400.0, 100.0], vec![]);
    let main = piece([0.0, 0.0, 400.0, 200.0], vec![section(0.0), section(100.0)]);
    let page = piece([0.0, 0.0, 400.0, 300.0], vec![main, section(200.0)]);
    let own = flat(page);
    assert_eq!(own.kids().len(), 3);
    // Nothing is there that isn't a box.
    assert!(flat(piece([0.0; 4], vec![])).kids().is_empty());
}

proptest! {
    #![proptest_config(config(256))]

    #[test]
    fn numbers_are_as_short_as_nobody_sees(own in -5_000.0..5_000.0_f64) {
        let short = number(own);
        prop_assert!((short.as_f64().unwrap() - own).abs() <= 0.005 + 1e-9);
        prop_assert!(short.to_string().trim_start_matches('-').len() <= 7);
        prop_assert_eq!(number(short.as_f64().unwrap()), short);
    }

    #[test]
    fn what_comes_later_on_the_whole_is_on_top(
        first in proptest::collection::vec(0..1_000_i64, 1..5),
        by in 1..50_i64,
    ) {
        let all = |more: i64| {
            let all = first.iter().map(|own| Painted::at(own + more));
            all.reduce(Painted::and).unwrap()
        };
        prop_assert!(all(by).is_after(all(0)));
        prop_assert!(!all(0).is_after(all(by)));
    }
}
