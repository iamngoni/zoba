//
//  Zoba
//  order_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for the order things are painted in.

use proptest::prelude::*;
use zoba_file::testing::config;

use super::*;
use crate::testing::{element, text};

/// An element that the browser paints with this layer.
fn at(name: &str, layer: i64, own: &[(&str, &str)], kids: Vec<Kid>) -> Kid {
    let usual = [
        ("float", "none"),
        ("position", "static"),
        ("overflow-x", "visible"),
        ("overflow-y", "visible"),
        ("display", "block"),
    ];
    let mut all = own.to_vec();
    all.extend(
        usual
            .into_iter()
            .filter(|(name, _)| !own.iter().any(|(one, _)| one == name)),
    );
    Kid::Element(Element {
        paint: layer,
        kids,
        ..element(name, [0.0; 4], &all)
    })
}

fn words(own: &str, layer: i64) -> Kid {
    let Kid::Text(mut own) = text(own, [0.0; 4], &[]) else {
        unreachable!("a text")
    };
    own.paint = layer;
    Kid::Text(own)
}

/// Everything in something, from what is painted first to what is last.
fn painted(own: Kid) -> String {
    fn gather(own: &Kid, to: &mut Vec<(i64, String)>) {
        match own {
            Kid::Text(own) => to.push((own.paint, String::from_utf16_lossy(&own.written))),
            Kid::Element(own) => {
                to.push((own.paint, own.tag.clone()));
                own.kids.iter().for_each(|own| gather(own, to));
            }
        }
    }
    let Kid::Element(mut root) = own else {
        unreachable!("an element")
    };
    sort(&mut root);
    let mut all = Vec::new();
    gather(&Kid::Element(root), &mut all);
    all.sort();
    let all: Vec<String> = all.into_iter().map(|(_, own)| own).collect();
    all.join(" ")
}

#[test]
fn boxes_come_before_what_floats_and_that_before_words() {
    let page = at(
        "page",
        0,
        &[],
        vec![
            at("first", 0, &[], vec![words("one", 0)]),
            at("aside", 0, &[("float", "left")], vec![words("two", 0)]),
            at(
                "second",
                0,
                &[],
                vec![at(
                    "mark",
                    0,
                    &[("display", "inline")],
                    vec![words("three", 0)],
                )],
            ),
        ],
    );
    assert_eq!(painted(page), "page first second aside two one mark three");
}

#[test]
fn what_stands_in_a_row_is_painted_with_all_that_it_holds() {
    let kids = || {
        vec![
            at("first", 0, &[], vec![words("one", 0)]),
            at("second", 0, &[], vec![words("two", 0)]),
        ]
    };
    let row = at("row", 0, &[("display", "flex")], kids());
    assert_eq!(painted(row), "row first one second two");
    let column = at("column", 0, &[], kids());
    assert_eq!(painted(column), "column first second one two");
    let key = [("display", "inline-block")];
    let line = at(
        "line",
        0,
        &[],
        vec![words("a", 0), at("key", 0, &key, kids()), words("b", 0)],
    );
    assert_eq!(painted(line), "line a key first second one two b");
}

#[test]
fn layers_lie_over_what_flows_or_under_it() {
    let below = [("position", "absolute"), ("z-index", "-1")];
    let over = [("position", "absolute"), ("z-index", "2")];
    let placed = [("position", "relative"), ("z-index", "0")];
    // The browser numbers them 1 to 4: what lies under, what flows, and what
    // lies over it.
    let page = at(
        "page",
        1,
        &[],
        vec![
            at(
                "ground",
                2,
                &placed,
                vec![words("words", 2), at("under", 3, &below, Vec::new())],
            ),
            at("over", 4, &over, vec![words("top", 4)]),
            words("flows", 1),
        ],
    );
    assert_eq!(painted(page), "page flows ground under words over top");
}

#[test]
fn what_only_hides_what_sticks_out_flows_with_the_rest() {
    let cut = |more: &[(&'static str, &'static str)]| {
        let mut own = vec![("overflow-x", "hidden"), ("overflow-y", "hidden")];
        own.extend_from_slice(more);
        let page = at(
            "page",
            0,
            &[],
            vec![
                at("cut", 1, &own, vec![words("one", 1)]),
                at("after", 0, &[], vec![words("two", 0)]),
            ],
        );
        painted(page)
    };
    assert_eq!(cut(&[]), "page cut after one two");
    // One that is faded is painted for itself, and over the others.
    assert_eq!(cut(&[("opacity", "0.5")]), "page after two cut one");
    assert_eq!(cut(&[("position", "relative")]), "page after two cut one");
}

/// Numbers as browsers give them: words have that of what they are in, and
/// nothing goes back to that of the page.
fn numbered(own: &mut Element) {
    let layer = own.paint;
    for kid in &mut own.kids {
        match kid {
            Kid::Text(own) => own.paint = layer,
            Kid::Element(own) => {
                own.paint = if own.paint == 0 { layer } else { own.paint };
                numbered(own);
            }
        }
    }
}

fn anything() -> impl Strategy<Value = Kid> {
    let leaf = (0..4_i64).prop_map(|layer| words("w", layer));
    leaf.prop_recursive(4, 40, 5, |inner| {
        let own = (
            0..5_i64,
            prop::sample::select(vec!["block", "inline", "flex", "inline-block"]),
            prop::sample::select(vec!["none", "left"]),
            prop::sample::select(vec!["static", "relative", "absolute"]),
            prop::sample::select(vec!["auto", "-1", "3"]),
            prop::collection::vec(inner, 0..5),
        );
        own.prop_map(|(layer, display, float, position, level, kids)| {
            let own = [
                ("display", display),
                ("float", float),
                ("position", position),
                ("z-index", level),
            ];
            at("e", layer, &own, kids)
        })
    })
}

proptest! {
    #![proptest_config(config(128))]

    #[test]
    fn every_part_gets_a_number_of_its_own(kids in prop::collection::vec(anything(), 0..6)) {
        let Kid::Element(mut root) = at("page", 0, &[], kids) else { unreachable!() };
        numbered(&mut root);
        sort(&mut root);
        let mut all = Vec::new();
        each(&mut root, &mut |own| all.push(*own));
        let first = all[0];
        prop_assert!(all.iter().all(|own| own % ROOM == 0), "with room between them");
        let count = all.len();
        all.sort_unstable();
        all.dedup();
        prop_assert_eq!(all.len(), count);
        prop_assert_eq!(all.last().copied(), Some(nth_of(count - 1) * ROOM));
        prop_assert_eq!(first, 0, "the page is under everything");
    }
}
