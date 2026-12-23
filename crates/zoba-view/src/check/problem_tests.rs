//
//  Zoba
//  problem_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for how problems are put into words.

use zoba_file::Color;

use super::*;

fn spot(name: &str) -> Spot {
    Spot {
        path: "aaaaaaaa/bbbbbbbb".parse().unwrap(),
        name: name.into(),
    }
}

#[test]
fn layers_are_named_so_they_can_be_found() {
    assert_eq!(spot("Rent").to_string(), "\"Rent\" (`aaaaaaaa/bbbbbbbb`)");
    assert_eq!(spot("").to_string(), "`aaaaaaaa/bbbbbbbb`");
}

#[test]
fn numbers_are_short() {
    let all = [
        (12.0, "12"),
        (12.04, "12"),
        (12.06, "12.1"),
        (-0.01, "0"),
        (0.35, "0.4"),
    ];
    for (number, text) in all {
        assert_eq!(Short(number).to_string(), text);
    }
}

#[test]
fn contrast_never_looks_like_enough() {
    let low = Problem::Contrast {
        ink: Color::rgb(0x77, 0x77, 0x77),
        ground: Color::WHITE,
        ratio: 4.478,
        needs: 4.5,
        better: Color::rgb(0x76, 0x76, 0x76),
        in_places: true,
    };
    assert_eq!(
        low.to_string(),
        "its words are #777777 on #FFFFFF in places, a contrast of 4.4. 4.5 is easy to read, \
         which #767676 has"
    );
    assert_eq!(low.weight(), Weight::Maybe);
}

#[test]
fn what_may_be_meant_weighs_less() {
    let full = |is_cut, is_padding| Problem::TooFull {
        needs: 120.0,
        has: 100.0,
        side: Edge::Right,
        is_cut,
        is_padding,
    };
    let what = "what is in it needs 120 across, and there is room for 100. ";
    let all = [
        (
            full(false, false),
            Weight::Likely,
            "It sticks out on the right",
        ),
        (
            full(true, false),
            Weight::Maybe,
            "The rest is cut off on the right, which is fine if it scrolls",
        ),
        (
            full(false, true),
            Weight::Maybe,
            "20 of its padding on the right is used up",
        ),
    ];
    for (problem, weight, rest) in all {
        assert_eq!(problem.weight(), weight);
        assert_eq!(problem.to_string(), format!("{what}{rest}"));
    }
    let out = |side, is_cut| Problem::TextOut {
        of: spot("Home"),
        side,
        by: 12.0,
        is_cut,
    };
    assert_eq!(out(Edge::Left, true).weight(), Weight::Likely);
    assert_eq!(out(Edge::Bottom, true).weight(), Weight::Maybe);
    for (side, name) in [
        (Edge::Top, "top"),
        (Edge::Right, "right"),
        (Edge::Bottom, "bottom"),
        (Edge::Left, "left"),
    ] {
        let text = out(side, false).to_string();
        assert!(
            text.contains(&format!("12 past the {name} edge of \"Home\"")),
            "{text}"
        );
        assert!(!text.contains("cuts"), "{text}");
    }
    assert!(
        out(Edge::Top, true)
            .to_string()
            .ends_with("which cuts them off")
    );
}

#[test]
fn every_line_has_a_name() {
    let names: Vec<_> = [
        Line::Left,
        Line::Center,
        Line::Right,
        Line::Top,
        Line::Middle,
        Line::Bottom,
    ]
    .iter()
    .map(ToString::to_string)
    .collect();
    let mut without_repeats = names.clone();
    without_repeats.dedup();
    assert_eq!(names.len(), without_repeats.len());
    let off = Problem::NotInLine {
        line: Line::Left,
        at: 25.0,
        others: 24.0,
        count: 3,
    };
    assert_eq!(
        off.to_string(),
        "its left side is 25, and that of 3 beside it is 24"
    );
}
