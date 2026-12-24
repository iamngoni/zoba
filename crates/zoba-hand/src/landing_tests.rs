//
//  Zoba
//  landing_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use serde_json::{Value as Json, json};
use zoba_doc::testing::path;

use super::*;
use crate::testing::{page, view};

fn dot(id: &str) -> Json {
    json!({"id": id, "type": "rect", "w": 40, "h": 40, "fill": "#2F9E80"})
}

fn dots(count: usize) -> Vec<Json> {
    (0..count).map(|at| dot(&format!("dot0000{at}"))).collect()
}

/// What something at a point lands in, and before what.
fn land(view: &View, at: (f64, f64), moving: &[&str]) -> (String, At) {
    let moving: Vec<Path> = moving.iter().map(|own| path(own)).collect();
    let landing = Landing::at(view, page(), at, &cargo(view, &moving, None));
    (landing.into.to_string(), landing.at)
}

fn line(view: &View, at: (f64, f64)) -> [(f64, f64); 2] {
    let landing = Landing::at(view, page(), at, &Cargo::default());
    landing.line.unwrap()
}

fn ahead(id: &str) -> At {
    At::Before(id.parse().unwrap())
}

#[test]
fn it_lands_in_the_innermost_frame() {
    let view = view(&[
        json!({"id": "screen00", "type": "frame", "w": 200, "h": 300, "fill": "#FFFFFF",
        "children": [
            {"id": "card0000", "type": "frame", "x": 10, "y": 10, "w": 100, "h": 100},
            {"id": "locked00", "type": "frame", "x": 10, "y": 150, "w": 100, "h": 100,
             "locked": true},
            {"id": "over0000", "type": "rect", "w": 60, "h": 60, "fill": "#17231F"},
        ]}),
        json!({"id": "other000", "type": "frame", "x": 300, "w": 80, "h": 80, "fill": "#FFFFFF",
            "children": [dot("dotB0000")]}),
    ]);
    // Frames count even where nothing of them can be seen, or something else
    // is over them.
    assert_eq!(land(&view, (50.0, 50.0), &[]).0, "card0000");
    assert_eq!(land(&view, (150.0, 50.0), &[]).0, "screen00");
    assert_eq!(land(&view, (50.0, 200.0), &[]).0, "screen00");
    assert_eq!(land(&view, (250.0, 50.0), &[]).0, page().to_string());
    // Not in itself.
    assert_eq!(land(&view, (50.0, 50.0), &["card0000"]).0, "screen00");
    // A screen goes into a larger one, but not the other way round.
    assert_eq!(land(&view, (150.0, 50.0), &["other000"]).0, "screen00");
    assert_eq!(
        land(&view, (310.0, 50.0), &["screen00"]).0,
        page().to_string()
    );
}

#[test]
fn a_drawing_takes_nothing_in() {
    let mark = json!({"id": "mark0000", "type": "path", "x": 10, "y": 10, "d": "M0 0H40V40Z", "fill": "#17231F"});
    let logo = |x: i32, keys: Json| {
        let mut logo = json!({"id": format!("logo{x:04}"), "type": "frame", "x": x, "w": 100, "h": 100,
            "children": [{"id": format!("both{x:04}"), "type": "group", "children": [mark.clone()]}, dot(&format!("dot{x:05}"))]});
        logo["children"][0]["children"][0]["id"] = json!(format!("mark{x:04}"));
        logo.as_object_mut()
            .unwrap()
            .extend(keys.as_object().unwrap().clone());
        logo
    };
    let view = view(&[
        logo(0, json!({})),
        logo(200, json!({"fill": "#FFFFFF"})),
        logo(400, json!({"layout": "row"})),
    ]);
    let at = |x: f64, moving: &[&str]| land(&view, (x + 90.0, 90.0), moving).0;
    assert_eq!(at(0.0, &[]), page().to_string());
    // What was in it stays in it.
    assert_eq!(at(0.0, &["dot00000"]), "logo0000");
    // These hold whatever one puts there.
    assert_eq!(at(200.0, &[]), "logo0200");
    assert_eq!(at(400.0, &[]), "logo0400");
}

#[test]
fn in_a_layout_it_goes_between_others() {
    let row = json!({"id": "row00000", "type": "frame", "x": 100, "y": 100, "layout": "row",
        "gap": 10, "padding": 20, "children": dots(3)});
    let row = view(&[row]);
    let at = |x, moving: &[&str]| land(&row, (x, 130.0), moving).1;
    assert_eq!(at(125.0, &[]), ahead("dot00000"));
    assert_eq!(at(145.0, &[]), ahead("dot00001"));
    assert_eq!(at(180.0, &[]), ahead("dot00001"));
    assert_eq!(at(250.0, &[]), At::End);
    // Without the one that moves.
    assert_eq!(at(145.0, &["dot00001"]), ahead("dot00002"));
    assert_eq!(line(&row, (180.0, 130.0)), [(165.0, 120.0), (165.0, 160.0)]);
    assert_eq!(line(&row, (125.0, 130.0)), [(115.0, 120.0), (115.0, 160.0)]);
    assert_eq!(line(&row, (250.0, 130.0)), [(265.0, 120.0), (265.0, 160.0)]);

    let column = view(&[
        json!({"id": "column00", "type": "frame", "layout": "column", "gap": 10,
        "padding": 20, "children": dots(3)}),
    ]);
    assert_eq!(land(&column, (30.0, 45.0), &[]).1, ahead("dot00001"));
    assert_eq!(line(&column, (30.0, 45.0)), [(20.0, 65.0), (60.0, 65.0)]);
    let empty = view(&[
        json!({"id": "column00", "type": "frame", "layout": "column", "w": 90,
        "h": 90}),
    ]);
    assert_eq!(
        land(&empty, (30.0, 45.0), &[]),
        ("column00".into(), At::End)
    );
}

#[test]
fn in_rows_it_goes_in_the_nearest_one() {
    for grid in [
        json!({"layout": "row", "wrap": true, "w": 90}),
        json!({"layout": "grid", "columns": 2}),
    ] {
        let mut frame = json!({"id": "grid0000", "type": "frame", "gap": 10,
            "children": dots(5)});
        frame
            .as_object_mut()
            .unwrap()
            .extend(grid.as_object().unwrap().clone());
        let view = view(&[frame]);
        let at = |x, y| land(&view, (x, y), &[]).1;
        assert_eq!(at(5.0, 20.0), ahead("dot00000"), "{grid}");
        assert_eq!(at(65.0, 20.0), ahead("dot00001"));
        assert_eq!(
            at(85.0, 20.0),
            ahead("dot00002"),
            "the start of the next row"
        );
        assert_eq!(at(5.0, 60.0), ahead("dot00002"));
        assert_eq!(at(65.0, 120.0), At::End);
        assert_eq!(line(&view, (65.0, 60.0)), [(45.0, 50.0), (45.0, 90.0)]);
    }
}

#[test]
fn a_group_keeps_what_was_in_it() {
    let view = view(&[
        json!({"id": "screen00", "type": "frame", "w": 200, "h": 300,
        "fill": "#FFFFFF", "children": [
            {"id": "group000", "type": "group", "x": 50, "y": 50, "children": [
                dot("dot0000A"),
                {"id": "dot0000B", "type": "rect", "x": 60, "y": 60, "w": 40, "h": 40,
                 "fill": "#17231F"},
            ]},
            dot("dot0000C"),
        ]}),
    ]);
    assert_eq!(land(&view, (100.0, 100.0), &["dot0000A"]).0, "group000");
    assert_eq!(land(&view, (180.0, 100.0), &["dot0000A"]).0, "screen00");
    assert_eq!(land(&view, (100.0, 100.0), &["dot0000C"]).0, "screen00");
    let now = Landing::of(&view, page(), &path("dot0000B")).unwrap();
    assert_eq!((now.into, now.flows), (path("group000"), false));
    assert_eq!(now.way.apply(60.0, 60.0), (110.0, 110.0));
    let top = Landing::of(&view, page(), &path("screen00")).unwrap();
    assert_eq!(top, Landing::on_page(page()));
    assert_eq!(Landing::of(&view, page(), &path("n0where1")), None);
}

#[test]
fn only_the_slots_of_a_use_take_layers() {
    let view = view(&[
        json!({"id": "sheet000", "type": "frame", "component": true, "x": 500, "w": 200,
        "h": 200, "fill": "#FFFFFF", "children": [
            {"id": "slot0000", "type": "frame", "slot": true, "y": 100, "w": 200, "h": 100},
        ]}),
        json!({"id": "use00000", "type": "use", "of": "sheet000"}),
    ]);
    assert_eq!(land(&view, (50.0, 150.0), &[]).0, "use00000/slot0000");
    assert_eq!(land(&view, (50.0, 50.0), &[]).0, page().to_string());
    assert_eq!(land(&view, (550.0, 50.0), &[]).0, "sheet000");
}
