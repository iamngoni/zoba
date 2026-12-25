//
//  Zoba
//  room_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for the room that lines have.

use proptest::prelude::*;
use zoba_file::testing::config;

use super::*;
use crate::testing::element;

fn columns(styles: &[(&str, &str)]) -> Option<Vec<(f64, f64)>> {
    let mut all = vec![("display", "block"), ("font-size", "16px")];
    all.extend(styles);
    Columns::of(&element("div", [10.0, 0.0, 320.0, 200.0], &all)).map(|own| own.all)
}

#[test]
fn columns_are_as_many_as_fit_and_were_asked_for() {
    assert_eq!(columns(&[]), None);
    assert_eq!(columns(&[("column-count", "auto")]), None);
    let two = [(10.0, 162.0), (178.0, 330.0)];
    assert_eq!(
        columns(&[("column-count", "2"), ("column-gap", "normal")]).unwrap(),
        two
    );
    assert_eq!(
        columns(&[("column-width", "150px"), ("column-gap", "normal")]).unwrap(),
        two
    );
    // As wide as they should be at least, and no more than were asked for.
    let least = [("column-width", "100px"), ("column-gap", "10px")];
    assert_eq!(columns(&least).unwrap().len(), 3);
    let both = [
        ("column-width", "100px"),
        ("column-count", "2"),
        ("column-gap", "10px"),
    ];
    assert_eq!(columns(&both).unwrap().len(), 2);
    assert_eq!(
        columns(&[("column-width", "900px")]).unwrap(),
        [(10.0, 330.0)]
    );
}

#[test]
fn a_box_is_in_the_column_that_holds_all_of_it() {
    let own = Columns {
        all: vec![(0.0, 100.0), (120.0, 220.0)],
        gap: 20.0,
    };
    assert_eq!(own.holding(&Rect::new(0.0, 0.0, 100.0, 10.0)), Some(0));
    assert_eq!(own.holding(&Rect::new(130.0, 0.0, 50.0, 10.0)), Some(1));
    assert_eq!(own.holding(&Rect::new(0.0, 0.0, 220.0, 10.0)), None);
    assert_eq!(own.nth(105.0), 0, "the closest one");
    assert_eq!(own.nth(500.0), 1);
}

#[test]
fn lines_go_around_what_floats() {
    let mut room = Room::default();
    let left = [("float", "left"), ("margin-right", "10px")];
    room.float(&element("img", [0.0, 0.0, 90.0, 50.0], &left));
    let right = [("float", "right"), ("margin-left", "10px")];
    room.float(&element("img", [250.0, 40.0, 50.0, 50.0], &right));
    let holder = Rect::new(0.0, 0.0, 300.0, 400.0);
    let band = |x: f64, y: f64, w: f64| room.band(&holder, &Rect::new(x, y, w, 18.0));
    assert_eq!(band(100.0, 0.0, 180.0), (100.0, 300.0));
    assert_eq!(band(100.0, 35.0, 120.0), (100.0, 240.0));
    assert_eq!(band(0.0, 60.0, 200.0), (0.0, 240.0));
    assert_eq!(band(0.0, 100.0, 300.0), (0.0, 300.0));
    // Words that lie over a picture don't go around it.
    assert_eq!(band(20.0, 0.0, 180.0), (0.0, 300.0));
}

proptest! {
    #![proptest_config(config(256))]

    #[test]
    fn columns_share_the_width_evenly(count in 1..9_u32, gap in 0..30_u32) {
        let (count, gap) = (count.to_string(), format!("{gap}px"));
        let all = columns(&[("column-count", &count), ("column-gap", &gap)]).unwrap();
        prop_assert_eq!(all.len().to_string(), count);
        prop_assert!((all[0].0 - 10.0).abs() < 1e-9);
        prop_assert!((all[all.len() - 1].1 - 330.0).abs() < 1e-9);
        for two in all.windows(2) {
            prop_assert!(two[1].0 >= two[0].1 - 1e-9);
            prop_assert!(((two[0].1 - two[0].0) - (two[1].1 - two[1].0)).abs() < 1e-9);
        }
    }

    #[test]
    fn a_line_has_all_the_room_it_takes(
        floats in proptest::collection::vec((0..2_u8, 10..120_u32, 0..100_u32, 10..80_u32), 0..4),
        x in 0..200_u32, y in 0..160_u32, w in 10..200_u32,
    ) {
        let mut room = Room::default();
        for (side, w, y, h) in floats {
            let (w, y, h) = (f64::from(w), f64::from(y), f64::from(h));
            let (x, side) = if side == 0 { (0.0, "left") } else { (300.0 - w, "right") };
            room.float(&element("img", [x, y, w, h], &[("float", side)]));
        }
        let holder = Rect::new(0.0, 0.0, 300.0, 400.0);
        let line = Rect::new(f64::from(x), f64::from(y), f64::from(w).min(300.0 - f64::from(x)), 18.0);
        let (left, right) = room.band(&holder, &line);
        prop_assert!(left <= line.x + NEAR && right >= line.right() - NEAR);
        prop_assert!(left >= 0.0 && right <= 300.0);
    }
}
