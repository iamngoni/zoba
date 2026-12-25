//
//  Zoba
//  lines_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for sorting what stands in lines into them.

use proptest::prelude::*;
use zoba_file::testing::config;

use super::*;
use crate::testing::{element, text};

const LETTERS: [(&str, &str); 2] = [("display", "inline"), ("float", "none")];

/// Words that stand somewhere.
fn letters(rect: [f64; 4]) -> Kid {
    text("word", rect, &[])
}

/// What is on each line, by where it starts.
fn sorted(kids: &[Kid]) -> Vec<Vec<f64>> {
    let mut all = Gathered::default();
    gather(kids, Around::PLAIN, &mut all);
    let lines = lines(all.items);
    let start = |own: &Item<'_>| own.rect().map(|own| own.x);
    lines
        .iter()
        .map(|line| line.items.iter().filter_map(start).collect())
        .collect()
}

#[test]
fn boxes_and_letters_beside_each_other_are_a_line() {
    // An icon is higher than the letters, and a small sign stands lower.
    let icon = [("display", "inline-block"), ("float", "none")];
    let icon = element("img", [40.0, 0.0, 24.0, 24.0], &icon);
    let kids = [
        letters([0.0, 4.0, 36.0, 18.0]),
        Kid::Element(icon),
        letters([70.0, 12.0, 20.0, 10.0]),
        letters([0.0, 28.0, 50.0, 18.0]),
    ];
    assert_eq!(sorted(&kids), [vec![0.0, 40.0, 70.0], vec![0.0]]);
}

#[test]
fn a_page_may_end_lines_itself() {
    let kids = [
        letters([0.0, 0.0, 30.0, 18.0]),
        Kid::Element(element("br", [30.0, 0.0, 0.0, 18.0], &LETTERS)),
        letters([0.0, 24.0, 30.0, 18.0]),
    ];
    let mut all = Gathered::default();
    gather(&kids, Around::PLAIN, &mut all);
    let lines = lines(all.items);
    let ends: Vec<bool> = lines.iter().map(|own| own.is_ended).collect();
    assert_eq!(ends, [true, false]);
}

#[test]
fn what_floats_or_has_its_own_place_is_in_no_line() {
    let float = element("img", [0.0, 0.0, 40.0, 40.0], &[("float", "left")]);
    let free = [("float", "none"), ("position", "absolute")];
    let free = element("b", [0.0, 0.0, 10.0, 10.0], &free);
    let kids = [
        Kid::Element(float),
        Kid::Element(free),
        letters([44.0, 0.0, 30.0, 18.0]),
    ];
    let mut all = Gathered::default();
    gather(&kids, Around::PLAIN, &mut all);
    assert_eq!((all.items.len(), all.apart.len()), (1, 2));
}

#[test]
fn links_and_how_much_is_seen_go_along_with_letters() {
    let mut inner = element(
        "span",
        [0.0, 0.0, 30.0, 18.0],
        &[
            ("display", "inline"),
            ("float", "none"),
            ("opacity", "0.5"),
            ("vertical-align", "super"),
        ],
    );
    inner.kids = vec![letters([0.0, 0.0, 30.0, 18.0])];
    let mut link = element(
        "a",
        [0.0, 0.0, 30.0, 18.0],
        &[("display", "inline"), ("float", "none"), ("opacity", "0.5")],
    );
    link.attributes = vec![("href".to_owned(), "https://zoba.dev".to_owned())];
    link.kids = vec![Kid::Element(inner)];
    let kids = [Kid::Element(link)];
    let mut all = Gathered::default();
    gather(&kids, Around::PLAIN, &mut all);
    let [Item::Letters(own)] = all.items.as_slice() else {
        panic!("one word");
    };
    assert_eq!((own.link, own.is_raised), (Some("https://zoba.dev"), true));
    assert_eq!(own.opacity.to_bits(), 0.25_f64.to_bits());
}

proptest! {
    #![proptest_config(config(256))]

    #[test]
    fn everything_stays_in_order_and_on_its_line(
        rows in proptest::collection::vec(proptest::collection::vec((6..60_u32, 8..18_u32), 1..6), 1..6),
        pitch in 20..40_u32,
    ) {
        // Letters of any size stand on the same line, as browsers put them.
        let mut kids = Vec::new();
        let mut wanted = Vec::new();
        for (at, row) in rows.iter().enumerate() {
            #[expect(clippy::cast_precision_loss, reason = "a few")]
            let line = at as f64 * f64::from(pitch) + 18.0;
            let mut x = 0.0;
            let mut starts = Vec::new();
            for (wide, high) in row {
                let (wide, high) = (f64::from(*wide), f64::from(*high));
                kids.push(letters([x, line - high * 0.8, wide, high]));
                starts.push(x);
                x += wide;
            }
            wanted.push(starts);
        }
        prop_assert_eq!(sorted(&kids), wanted);
    }
}
