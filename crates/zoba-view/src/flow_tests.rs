//
//  Zoba
//  flow_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for layouts made from places, and places made from layouts.

use proptest::prelude::*;
use serde_json::{Value as Json, json};
use zoba_doc::{
    Document,
    testing::{design, id, map, path},
};
use zoba_file::Id;

use super::*;
use crate::testing::studio;

fn views() -> Views {
    Views::new(&studio())
}

/// The upright box of a layer on the page.
fn place(doc: &Document, layer: &str) -> [f64; 4] {
    let view = views().of(doc);
    let own = path(layer);
    let laid = view.holder(&own).expect("a layer that is shown");
    let bounds = laid.find(&own).expect("the layer").bounds();
    [bounds.x, bounds.y, bounds.w, bounds.h].map(|value| (value * 100.0).round() / 100.0)
}

fn keys(doc: &Document, layer: &str) -> Json {
    let mut keys = doc.layer(id(layer)).expect("a layer").to_json();
    for own in ["layer", "in", "type", "fill", "at"] {
        keys.shift_remove(own);
    }
    Json::Object(keys)
}

fn order(doc: &Document, layer: &str) -> Vec<String> {
    let children = doc.children(&path(layer)).iter();
    children.map(Id::to_string).collect()
}

fn after(
    doc: &Document,
    change: impl FnOnce(&Views, &mut Draft) -> Result<(), EditError>,
) -> Result<Document, String> {
    let mut draft = Draft::new(doc);
    change(&views(), &mut draft).map_err(|error| error.to_string())?;
    Ok(draft.finish().0)
}

fn rect(id: &str, [x, y, w, h]: [i32; 4]) -> Json {
    json!({"id": id, "type": "rect", "x": x, "y": y, "w": w, "h": h, "fill": "#17231F"})
}

fn frame(id: &str, [x, y, w, h]: [i32; 4], children: Vec<Json>) -> Json {
    json!({"id": id, "type": "frame", "x": x, "y": y, "w": w, "h": h, "children": children})
}

fn laid_out(frame: Json) -> Document {
    let doc = design(&[frame]);
    after(&doc, |views, draft| {
        views.lay_out(draft, &path("frame001"), None)
    })
    .expect("a layout")
}

#[test]
fn boxes_are_in_rows() {
    let boxes = |all: &[[f64; 4]]| -> Vec<Rect> {
        all.iter()
            .map(|[x, y, w, h]| Rect::new(*x, *y, *w, *h))
            .collect()
    };
    let mixed = boxes(&[
        [200.0, 0.0, 50.0, 100.0],
        [0.0, 10.0, 50.0, 40.0],
        [100.0, 0.0, 50.0, 120.0],
        [0.0, 200.0, 300.0, 20.0],
    ]);
    assert_eq!(rows(&mixed), [vec![1, 2, 0], vec![3]]);
    // What is beside something tall starts a row of its own when it is under
    // what is already there.
    let beside = boxes(&[
        [0.0, 0.0, 100.0, 900.0],
        [120.0, 0.0, 200.0, 60.0],
        [120.0, 80.0, 200.0, 60.0],
    ]);
    assert_eq!(rows(&beside), [vec![0, 1], vec![2]]);
    assert_eq!(rows(&[]), Vec::<Vec<usize>>::new());
}

#[test]
fn a_column_is_read_from_places() {
    let doc = laid_out(frame(
        "frame001",
        [50, 60, 300, 400],
        vec![
            rect("two00001", [20, 84, 260, 40]),
            rect("one00001", [20, 20, 260, 48]),
            rect("thr00001", [20, 140, 100, 40]),
        ],
    ));
    assert_eq!(
        keys(&doc, "frame001"),
        json!({"x": 50, "y": 60, "w": 300, "h": 400, "layout": "column", "gap": 16, "padding": 20})
    );
    assert_eq!(
        order(&doc, "frame001"),
        ["one00001", "two00001", "thr00001"]
    );
    assert_eq!(keys(&doc, "one00001"), json!({"w": "fill", "h": 48}));
    assert_eq!(keys(&doc, "thr00001"), json!({"w": 100, "h": 40}));
    assert_eq!(place(&doc, "two00001"), [70.0, 144.0, 260.0, 40.0]);
    assert_eq!(place(&doc, "thr00001"), [70.0, 200.0, 100.0, 40.0]);
}

#[test]
fn a_frame_that_fits_its_layers_hugs_them() {
    // A button: a label with as much room on either side.
    let doc = laid_out(frame(
        "frame001",
        [0, 0, 120, 40],
        vec![
            rect("icon0001", [16, 10, 20, 20]),
            rect("text0001", [44, 12, 60, 16]),
        ],
    ));
    assert_eq!(
        keys(&doc, "frame001"),
        json!({"layout": "row", "gap": 8, "padding": [10, 16], "align": "center"})
    );
    assert_eq!(place(&doc, "frame001"), [0.0, 0.0, 120.0, 40.0]);
    assert_eq!(place(&doc, "icon0001"), [16.0, 10.0, 20.0, 20.0]);
    assert_eq!(place(&doc, "text0001"), [44.0, 12.0, 60.0, 16.0]);
}

#[test]
fn what_is_in_the_middle_or_at_the_end_stays_there() {
    let doc = laid_out(frame(
        "frame001",
        [0, 0, 400, 300],
        vec![rect("only0001", [180, 130, 40, 40])],
    ));
    assert_eq!(
        keys(&doc, "frame001"),
        json!({"w": 400, "h": 300, "layout": "column", "justify": "center", "align": "center"})
    );
    assert_eq!(place(&doc, "only0001"), [180.0, 130.0, 40.0, 40.0]);
    let doc = laid_out(frame(
        "frame001",
        [0, 0, 400, 60],
        vec![
            rect("one00001", [240, 10, 60, 40]),
            rect("two00001", [320, 10, 60, 40]),
        ],
    ));
    let own = keys(&doc, "frame001");
    assert_eq!(own["justify"], "end");
    assert_eq!(own["padding"], json!([10, 20]));
    assert_eq!(place(&doc, "one00001"), [240.0, 10.0, 60.0, 40.0]);
    assert_eq!(place(&doc, "two00001"), [320.0, 10.0, 60.0, 40.0]);
}

#[test]
fn a_grid_is_read_from_places() {
    let cells = (0..5).map(|at| {
        let (column, row) = (at % 3, at / 3);
        rect(
            &format!("cell000{at}"),
            [16 + column * 112, 16 + row * 90, 100, 80],
        )
    });
    let doc = laid_out(frame("frame001", [0, 0, 356, 400], cells.collect()));
    assert_eq!(
        keys(&doc, "frame001"),
        json!({"h": 400, "layout": "grid", "columns": [100, 100, 100], "gap": [10, 12], "padding": 16})
    );
    for at in 0..5_i32 {
        let (column, row) = (f64::from(at % 3), f64::from(at / 3));
        assert_eq!(
            place(&doc, &format!("cell000{at}")),
            [16.0 + column * 112.0, 16.0 + row * 90.0, 100.0, 80.0]
        );
    }
    // In a frame that stays as wide as it is, they share its width.
    let cells = (0..4).map(|at| {
        let (column, row) = (at % 2, at / 2);
        rect(&format!("cell000{at}"), [column * 120, row * 120, 100, 100])
    });
    let doc = laid_out(frame("frame001", [0, 0, 500, 500], cells.collect()));
    assert_eq!(keys(&doc, "frame001")["columns"], 2);
}

#[test]
fn a_background_becomes_the_frames_own() {
    let ground = json!({"id": "back0001", "type": "rect", "x": 0, "y": 0, "w": 200, "h": 100, "fill": "#FFFFFF", "radius": 12});
    let label = rect("text0001", [20, 20, 160, 60]);
    let doc = laid_out(frame(
        "frame001",
        [0, 0, 200, 100],
        vec![ground.clone(), label.clone()],
    ));
    assert_eq!(order(&doc, "frame001"), ["text0001"]);
    let own = doc.layer(id("frame001")).expect("it").to_json();
    assert_eq!(own["fill"], "#FFFFFF");
    assert_eq!(own["radius"], 12);
    assert_eq!(own["padding"], 20);
    // One that isn't a plain rectangle stays, out of the layout.
    let mut picture = ground;
    picture["rotate"] = json!(180);
    let doc = laid_out(frame("frame001", [0, 0, 200, 100], vec![picture, label]));
    assert_eq!(order(&doc, "frame001"), ["back0001", "text0001"]);
    assert_eq!(keys(&doc, "back0001")["place"], "free");
    assert_eq!(place(&doc, "back0001"), [0.0, 0.0, 200.0, 100.0]);
    assert_eq!(place(&doc, "text0001"), [20.0, 20.0, 160.0, 60.0]);
}

#[test]
fn a_layout_only_changes_its_direction() {
    let doc = design(&[
        json!({"id": "frame001", "type": "frame", "layout": "row", "gap": 8, "children": [
            rect("one00001", [0, 0, 10, 10]), rect("two00001", [0, 0, 10, 10]),
        ]}),
    ]);
    let same = after(&doc, |views, draft| {
        views.lay_out(draft, &path("frame001"), None)
    });
    assert_eq!(keys(&same.expect("it"), "frame001"), keys(&doc, "frame001"));
    let turned = after(&doc, |views, draft| {
        views.lay_out(draft, &path("frame001"), Some(Axis::Down))
    })
    .expect("it");
    assert_eq!(keys(&turned, "frame001")["layout"], "column");
    assert_eq!(place(&turned, "two00001"), [0.0, 18.0, 10.0, 10.0]);
}

#[test]
fn an_empty_frame_keeps_its_size() {
    let doc = laid_out(frame("frame001", [0, 0, 200, 100], vec![]));
    assert_eq!(place(&doc, "frame001"), [0.0, 0.0, 200.0, 100.0]);
    assert_ne!(keys(&doc, "frame001")["layout"], Json::Null);
}

#[test]
fn a_layout_is_taken_away() {
    let doc = design(&[
        json!({"id": "frame001", "type": "frame", "x": 40, "y": 40, "w": 300, "layout": "column", "gap": 10, "padding": 20, "align": "stretch", "children": [
            {"id": "one00001", "type": "rect", "w": "fill", "h": 40, "fill": "#000000"},
            {"id": "two00001", "type": "frame", "h": 30, "children": [rect("in000001", [0, 0, 50, 10])]},
            {"id": "free0001", "type": "rect", "place": "free", "pin": "bottom-right", "x": 5, "y": 5, "w": 10, "h": 10, "fill": "#000000"},
        ]}),
    ]);
    let names = ["frame001", "one00001", "two00001", "in000001", "free0001"];
    let before = names.map(|name| place(&doc, name));
    let now = after(&doc, |views, draft| {
        views.lay_free(draft, &path("frame001"))
    })
    .expect("no layout");
    assert_eq!(names.map(|name| place(&now, name)), before);
    assert_eq!(
        keys(&now, "frame001"),
        json!({"x": 40, "y": 40, "w": 300, "h": 120})
    );
    assert_eq!(
        keys(&now, "two00001"),
        json!({"x": 20, "y": 70, "w": 260, "h": 30})
    );
    let again = after(&now, |views, draft| {
        views.lay_free(draft, &path("frame001"))
    });
    assert_eq!(
        keys(&again.expect("it"), "frame001"),
        keys(&now, "frame001")
    );
}

#[test]
fn only_frames_of_the_design_have_layouts() {
    let doc = design(&[
        json!({"id": "card0001", "type": "frame", "name": "Card", "component": true, "children": [{"id": "part0001", "type": "frame", "w": 10, "h": 10}]}),
        json!({"id": "use00001", "type": "use", "of": "card0001"}),
        rect("rect0001", [0, 0, 10, 10]),
    ]);
    let tries = [
        ("rect0001", "isn't a frame"),
        ("use00001", "belongs to a component"),
        ("use00001/part0001", "belongs to a component"),
    ];
    for (own, wanted) in tries {
        let error = after(&doc, |views, draft| views.lay_out(draft, &path(own), None));
        let error = error.expect_err("it can't");
        assert!(error.contains(wanted), "{own}: {error}");
        let error = after(&doc, |views, draft| views.lay_free(draft, &path(own)));
        assert!(error.expect_err("it can't").contains(wanted), "{own}");
    }
}

#[test]
fn tidying_up_makes_even_rows_and_columns() {
    let own = |layers: &[(&str, [i32; 4])]| {
        let doc = design(
            &layers
                .iter()
                .map(|(id, at)| rect(id, *at))
                .collect::<Vec<_>>(),
        );
        let paths: Vec<Path> = layers.iter().map(|(id, _)| path(id)).collect();
        let now = after(&doc, |views, draft| views.tidy(draft, &paths)).expect("tidy");
        let places = layers.iter().map(|(id, _)| {
            let [x, y, ..] = place(&now, id);
            (x, y)
        });
        places.collect::<Vec<_>>()
    };
    let row = own(&[
        ("one00001", [0, 0, 50, 50]),
        ("two00001", [60, 1, 50, 50]),
        ("thr00001", [135, 0, 50, 50]),
        ("fou00001", [195, 0, 50, 50]),
    ]);
    assert_eq!(row, [(0.0, 0.0), (60.0, 0.0), (120.0, 0.0), (180.0, 0.0)]);
    let column = own(&[("one00001", [5, 0, 50, 50]), ("two00001", [0, 70, 60, 50])]);
    assert_eq!(
        column,
        [(5.0, 0.0), (0.0, 70.0)],
        "lined up by their middles"
    );
    let grid = own(&[
        ("one00001", [0, 0, 50, 50]),
        ("two00001", [62, 4, 60, 50]),
        ("thr00001", [3, 70, 50, 50]),
        ("fou00001", [70, 66, 50, 50]),
    ]);
    assert_eq!(grid, [(0.0, 0.0), (67.0, 0.0), (0.0, 66.0), (67.0, 66.0)]);
    let doc = design(&[rect("one00001", [0, 0, 5, 5])]);
    let error = after(&doc, |views, draft| views.tidy(draft, &[path("one00001")]));
    assert_eq!(
        error.expect_err("one"),
        "tidying up takes at least 2 layers"
    );
}

#[test]
fn a_changed_layer_can_be_laid_out_right_away() {
    let doc = design(&[frame(
        "frame001",
        [0, 0, 300, 100],
        vec![rect("one00001", [10, 10, 80, 80])],
    )]);
    let now = after(&doc, |views, draft| {
        draft.update(&path("one00001"), &map(&json!({"x": 20})))?;
        views.lay_out(draft, &path("frame001"), Some(Axis::Across))
    })
    .expect("a layout");
    assert_eq!(place(&now, "one00001"), [20.0, 10.0, 80.0, 80.0]);
}

/// Layers one after another, as somebody careful would place them.
fn placed() -> impl Strategy<Value = (bool, i32, i32, i32, Vec<(i32, i32)>)> {
    let sizes = prop::collection::vec((8..120_i32, 8..120_i32), 1..7);
    (any::<bool>(), 0..40_i32, 0..40_i32, 0..40_i32, sizes)
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 60,
        rng_seed: proptest::test_runner::RngSeed::Fixed(24),
        ..ProptestConfig::default()
    })]

    /// A layout that is made from places keeps them, and taking it away again
    /// does too.
    #[test]
    fn layers_stay_where_they_are((is_row, gap, lead, more, sizes) in placed()) {
        let mut at = lead;
        let mut children = Vec::new();
        let mut across = 0;
        for (index, (w, h)) in sizes.iter().enumerate() {
            let id = format!("cell000{index}");
            let spot = if is_row { [at, lead, *w, *h] } else { [lead, at, *w, *h] };
            children.push(rect(&id, spot));
            at += gap + if is_row { *w } else { *h };
            across = across.max(if is_row { *h } else { *w });
        }
        let main = at - gap + lead;
        let cross = across + lead + more;
        let size = if is_row { [30, 40, main, cross] } else { [30, 40, cross, main] };
        let doc = design(&[frame("frame001", size, children)]);
        let mut names = vec!["frame001".to_owned()];
        names.extend((0..sizes.len()).map(|index| format!("cell000{index}")));
        let places = |doc: &Document| -> Vec<[f64; 4]> {
            names.iter().map(|name| place(doc, name)).collect()
        };
        let before = places(&doc);
        let axis = if is_row { Axis::Across } else { Axis::Down };
        let laid = after(&doc, |views, draft| {
            views.lay_out(draft, &path("frame001"), Some(axis))
        }).expect("a layout");
        let before = {
            let now = places(&laid);
            for (was, is) in before.iter().flatten().zip(now.iter().flatten()) {
                prop_assert!((was - is).abs() <= 0.5, "{was} {is} {}", keys(&laid, "frame001"));
            }
            now
        };
        let free = after(&laid, |views, draft| views.lay_free(draft, &path("frame001"))).expect("none");
        prop_assert_eq!(&places(&free), &before);
    }

    /// Mirroring twice changes nothing, however layers are turned.
    #[test]
    fn mirroring_twice_changes_nothing(
        turns in prop::collection::vec((0..360_i32, 0..4_usize, 0..200_i32, 0..200_i32), 1..4),
        across in any::<bool>(),
        around in 0..360_i32,
    ) {
        let flips = [json!(null), json!("x"), json!("y"), json!("xy")];
        let children: Vec<Json> = turns.iter().enumerate().map(|(index, (rotate, flip, x, y))| {
            json!({"id": format!("cell000{index}"), "type": "rect", "x": x, "y": y, "w": 40, "h": 20, "rotate": rotate, "flip": flips[*flip]})
        }).collect();
        let count = children.len();
        let mut holder = frame("frame001", [0, 0, 300, 300], children);
        holder["rotate"] = json!(around);
        let doc = design(&[holder]);
        let paths: Vec<Path> = (0..count).map(|index| path(&format!("cell000{index}"))).collect();
        let axis = if across { Axis::Across } else { Axis::Down };
        let corners = |doc: &Document| -> Vec<(f64, f64)> {
            let view = views().of(doc);
            paths.iter().flat_map(|own| {
                let laid = view.holder(own).expect("it");
                laid.find(own).expect("it").corners()
            }).collect()
        };
        let middle = |corners: &[(f64, f64)]| {
            let spot = |of: fn(&(f64, f64)) -> f64| {
                let all = corners.iter().map(of);
                let (least, most) = all.fold((f64::MAX, f64::MIN), |(least, most), at| (least.min(at), most.max(at)));
                f64::midpoint(least, most)
            };
            (spot(|at| at.0), spot(|at| at.1))
        };
        let before = corners(&doc);
        let once = after(&doc, |views, draft| views.mirror(draft, &paths, axis)).expect("mirrored");
        let (x, y) = middle(&before);
        for (was, is) in before.iter().zip(corners(&once)) {
            let wanted = if across { (x * 2.0 - was.0, was.1) } else { (was.0, y * 2.0 - was.1) };
            prop_assert!((wanted.0 - is.0).hypot(wanted.1 - is.1) < 0.05, "{wanted:?} {is:?}");
        }
        let twice = after(&once, |views, draft| views.mirror(draft, &paths, axis)).expect("mirrored");
        for (was, is) in before.iter().zip(corners(&twice)) {
            prop_assert!((was.0 - is.0).hypot(was.1 - is.1) < 0.05, "{was:?} {is:?}");
        }
    }
}
