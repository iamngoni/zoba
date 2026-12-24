//
//  Zoba
//  space_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for the spaces of a layout.

use proptest::prelude::*;
use serde_json::{Value as Json, json};
use zoba_file::Align;

use super::*;
use crate::place::tests::{placed, tree};

/// The spaces between layers, in short.
fn between(json: &Json) -> Vec<String> {
    let all = spaces(&placed(json)).into_iter().skip(4);
    let words = all.map(|own| {
        let Rect { x, y, w, h } = own.area;
        format!("{:?} {x},{y} {w}x{h}", own.kind)
    });
    words.collect()
}

fn boxes_of(sizes: &[(u32, u32)]) -> Vec<Json> {
    let sizes = sizes.iter();
    sizes
        .map(|(w, h)| json!({"type": "rect", "w": w, "h": h}))
        .collect()
}

#[test]
fn padding_is_on_every_side() {
    let node = placed(&json!({"type": "row", "w": 100, "h": 50, "padding": [1, 2, 3, 4]}));
    let all = spaces(&node);
    let areas: Vec<_> = all.iter().map(|own| (own.kind, own.area)).collect();
    assert_eq!(
        areas,
        [
            (SpaceKind::Top, Rect::new(0.0, 0.0, 100.0, 1.0)),
            (SpaceKind::Right, Rect::new(98.0, 0.0, 2.0, 50.0)),
            (SpaceKind::Bottom, Rect::new(0.0, 47.0, 100.0, 3.0)),
            (SpaceKind::Left, Rect::new(0.0, 0.0, 4.0, 50.0)),
        ]
    );
    let free = placed(&json!({"type": "frame", "w": 100, "h": 50, "padding": 8}));
    assert!(spaces(&free).is_empty(), "without a layout there are none");
}

#[test]
fn a_row_has_one_between_every_two() {
    let children = boxes_of(&[(20, 30), (40, 10), (10, 10)]);
    let mut row = json!({"type": "row", "h": 60, "gap": 12, "padding": 5, "children": children});
    assert_eq!(between(&row), ["Columns 25,5 12x50", "Columns 77,5 12x50"]);
    row["justify"] = json!("between");
    assert!(
        between(&row).is_empty(),
        "how far apart they are isn't the gap"
    );
    row["justify"] = json!("start");
    row["gap"] = json!(-8);
    assert_eq!(between(&row)[0], "Columns 17,5 8x50", "they overlap");
}

#[test]
fn lines_have_spaces_between_them_too() {
    let children = boxes_of(&[(40, 30), (40, 10), (60, 20)]);
    let row = json!({"type": "row", "w": 100, "wrap": true, "gap": [6, 10], "children": children});
    assert_eq!(between(&row), ["Columns 40,0 10x30", "Rows 0,30 100x6"]);
}

#[test]
fn a_column_has_rows() {
    let mut children = boxes_of(&[(20, 30), (40, 10)]);
    children.push(json!({"type": "rect", "place": "free", "x": 0, "y": 0, "w": 9, "h": 9}));
    let column =
        json!({"type": "column", "w": 80, "gap": 7, "padding": [0, 10], "children": children});
    assert_eq!(between(&column), ["Rows 10,30 60x7"]);
}

#[test]
fn a_grid_has_both() {
    let mut children = boxes_of(&[(20, 30), (40, 10), (10, 10)]);
    children[0]["span"] = json!(2);
    let mut grid = json!({"type": "grid", "columns": [50, "1fr", "hug"], "w": 200, "gap": [4, 10],
        "padding": 5, "children": children});
    assert_eq!(
        between(&grid),
        [
            "Columns 55,5 10x44",
            "Columns 145,5 10x44",
            "Rows 5,35 190x4"
        ],
        "the last column is as wide as the second layer"
    );
    grid["children"] = json!([]);
    assert!(between(&grid).is_empty());
}

proptest! {
    #![proptest_config(zoba_file::testing::config(384))]

    #[test]
    fn spaces_are_as_large_as_they_are_written(json in tree()) {
        let mut wrong = None;
        placed(&json).walk(&mut |node| {
            let layout = &node.layout;
            let padding = &layout.padding;
            for own in spaces(node) {
                let (size, wanted) = match own.kind {
                    SpaceKind::Columns => (own.area.w, layout.column_gap),
                    SpaceKind::Rows => (own.area.h, layout.row_gap),
                    SpaceKind::Top => (own.area.h, padding.top),
                    SpaceKind::Right => (own.area.w, padding.right),
                    SpaceKind::Bottom => (own.area.h, padding.bottom),
                    SpaceKind::Left => (own.area.w, padding.left),
                };
                if (size - wanted).abs() > 1e-6 {
                    wrong = Some((node.name.clone(), own, wanted));
                }
            }
        });
        prop_assert_eq!(wrong, None);
    }

    #[test]
    fn nothing_lies_in_a_space_of_a_row_or_column(json in tree()) {
        let mut wrong = None;
        placed(&json).walk(&mut |node| {
            if !matches!(node.layout.mode, LayoutMode::Row | LayoutMode::Column) {
                return;
            }
            for own in spaces(node).into_iter().skip(4) {
                for child in boxes(node) {
                    let across = child.right().min(own.area.right()) - child.x.max(own.area.x);
                    let down = child.bottom().min(own.area.bottom()) - child.y.max(own.area.y);
                    if across > 1e-6 && down > 1e-6 {
                        wrong = Some((node.name.clone(), own, child));
                    }
                }
            }
        });
        prop_assert_eq!(wrong, None);
    }

    #[test]
    fn what_is_in_a_grid_starts_where_a_space_ends(json in tree()) {
        let mut wrong = None;
        placed(&json).walk(&mut |node| {
            let layout = &node.layout;
            if layout.mode != LayoutMode::Grid {
                return;
            }
            let all = spaces(node);
            let ends = |kind: SpaceKind, first: f64, end: fn(&Rect) -> f64| {
                let own = all.iter().filter(move |own| own.kind == kind);
                own.map(move |own| end(&own.area)).chain([first]).collect::<Vec<_>>()
            };
            let columns = ends(SpaceKind::Columns, layout.padding.left, Rect::right);
            let rows = ends(SpaceKind::Rows, layout.padding.top, Rect::bottom);
            let is_among = |all: &[f64], at: f64| all.iter().any(|own| (own - at).abs() < 1e-6);
            for child in boxes(node) {
                let is_across = matches!(layout.justify, Justify::Center | Justify::End) || is_among(&columns, child.x);
                let is_down = matches!(layout.align, Align::Center | Align::End) || is_among(&rows, child.y);
                if !is_across || !is_down {
                    wrong = Some((node.name.clone(), child, columns.clone(), rows.clone()));
                }
            }
        });
        prop_assert_eq!(wrong, None);
    }
}
