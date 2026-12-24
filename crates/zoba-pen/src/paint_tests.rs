//
//  Zoba
//  paint_tests.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for fills, borders and effects.

#![allow(
    clippy::unwrap_used,
    clippy::needless_pass_by_value,
    reason = "tests may be blunt"
)]

use super::*;
use crate::testing::{Files, bring_with, design, layer, notes, one};

/// What a fill becomes, and what is said about it.
fn fill(paint: Json) -> (Json, Vec<String>) {
    let (layer, notes) = one(json!({"type": "rectangle", "fill": paint}));
    (layer.get("fill").cloned().unwrap_or_default(), notes)
}

fn quiet(paint: Json) -> Json {
    let (fill, notes) = fill(paint);
    assert!(notes.is_empty(), "{notes:?}");
    fill
}

fn stops() -> Json {
    json!([{"color": "#000", "position": 0}, {"color": "#FFF", "position": 1}])
}

#[test]
fn colours_come_across_however_they_are_written() {
    assert_eq!(quiet(json!("#abc")), "#AABBCC");
    assert_eq!(
        quiet(json!({"type": "color", "color": "#11223344"})),
        "#11223344"
    );
    assert_eq!(
        quiet(
            json!({"type": "color", "color": "#112233", "opacity": 0.5, "blendMode": "multiply"})
        ),
        json!({"paint": "solid", "color": "#112233", "opacity": 0.5, "blend": "multiply"})
    );
    assert_eq!(
        quiet(json!(["#000", "#FFF"])),
        json!(["#000000", "#FFFFFF"])
    );
    assert_eq!(
        quiet(json!({"type": "color", "color": "#000", "enabled": false, "blendMode": "normal"})),
        json!({"paint": "solid", "color": "#000000", "hidden": true})
    );
}

#[test]
fn what_can_not_be_read_is_left_out_and_reported() {
    let (none, notes) = fill(
        json!(["reddish", {"type": "sparkle"}, {"type": "color", "color": "#000", "blendMode": "odd"}]),
    );
    assert_eq!(none, "#000000");
    assert_eq!(
        notes,
        [
            "A colour isn't one Zoba can read, so it was left out (on one)",
            "A fill is of a kind Zoba doesn't know, so it was left out (on one)",
            "Zoba has no way of blending called `odd` (on one)",
        ]
    );
}

#[test]
fn a_straight_gradient_is_turned_on_a_square() {
    let line = |more: Json| {
        let mut paint = json!({"type": "gradient", "gradientType": "linear", "colors": stops()});
        paint
            .as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        let mut fill = quiet(paint);
        fill.as_object_mut().unwrap().shift_remove("stops");
        fill
    };
    // The first colour is at the bottom.
    assert_eq!(
        line(json!({})),
        json!({"paint": "linear", "from": [0.5, 1], "to": [0.5, 0]})
    );
    assert_eq!(
        line(json!({"rotation": 180})),
        json!({"paint": "linear", "from": [0.5, 0], "to": [0.5, 1]})
    );
    // It turns against the clock.
    assert_eq!(
        line(json!({"rotation": 90})),
        json!({"paint": "linear", "from": [1, 0.5], "to": [0, 0.5]})
    );
    assert_eq!(
        line(json!({"rotation": 45, "center": {"x": 0, "y": 0}, "size": {"height": 1}})),
        json!({"paint": "linear", "from": [0.35355, 0.35355], "to": [-0.35355, -0.35355], "stretch": true})
    );
}

#[test]
fn round_gradients_keep_their_shape() {
    let round = |kind: &str, turn: i32| {
        quiet(
            json!({"type": "gradient", "gradientType": kind, "rotation": turn, "center": {"x": 0.2, "y": 0.4},
            "size": {"width": 0.5, "height": 1}, "colors": stops()}),
        )
    };
    let both = json!([["#000000", 0], ["#FFFFFF", 1]]);
    assert_eq!(
        round("radial", 0),
        json!({"paint": "radial", "at": [0.2, 0.4], "size": [0.5, 1], "stops": both})
    );
    assert_eq!(
        round("radial", 90),
        json!({"paint": "radial", "at": [0.2, 0.4], "size": [0.5, 1], "angle": 270, "stretch": true, "stops": both})
    );
    assert_eq!(
        round("angular", -30),
        json!({"paint": "angular", "at": [0.2, 0.4], "size": [0.5, 1], "angle": 30, "stretch": true, "stops": both})
    );
    let odd = [
        json!({"type": "gradient", "gradientType": "spiral", "colors": stops()}),
        json!({"type": "gradient", "gradientType": "linear", "colors": []}),
        json!({"type": "gradient", "colors": stops()}),
        json!({"type": "gradient", "gradientType": "linear"}),
    ];
    for paint in odd {
        assert_eq!(quiet(paint), json!(null));
    }
}

#[test]
fn a_mesh_keeps_its_points_and_their_bends() {
    let colors = json!(["#000", "#111", "#222", "nope"]);
    let points = json!([[0, 0], {"position": [1, 0], "leftHandle": [-0.1, 0], "bottomHandle": [0, 0.2]}, [0, 1], [1, 1]]);
    let (fill, notes) = fill(
        json!({"type": "mesh_gradient", "columns": 2, "rows": 2, "colors": colors, "points": points}),
    );
    assert_eq!(
        fill["colors"],
        json!(["#000000", "#111111", "#222222", "#00000000"])
    );
    assert_eq!(
        fill["points"][1],
        json!({"at": [1, 0], "left": [-0.1, 0], "bottom": [0, 0.2]})
    );
    assert_eq!(notes.len(), 1);

    let even = quiet(
        json!({"type": "mesh_gradient", "columns": 2, "rows": 2, "colors": ["#000", "#111", "#222", "#333"], "points": []}),
    );
    assert_eq!(even.get("points"), None);
    for (columns, rows) in [(3, 2), (1, 2), (2, 40)] {
        let (fill, notes) = self::fill(
            json!({"type": "mesh_gradient", "columns": columns, "rows": rows, "colors": ["#000", "#111", "#222", "#333"]}),
        );
        assert_eq!((fill, notes.len()), (json!(null), 1));
    }
}

#[test]
fn a_picture_is_kept_in_the_file() {
    let svg = b"<svg xmlns='http://www.w3.org/2000/svg'/>".to_vec();
    let files = Files(vec![("mark.svg", svg)]);
    let made = bring_with(
        &design(json!([{"type": "rectangle", "id": "one", "fill": [
            {"type": "image", "url": "mark.svg", "mode": "contain", "transform": [2, 0, 0, 4, -0.5, -1]},
            {"type": "image", "url": "mark.svg", "mode": "odd", "transform": [0, 1, -1, 0, 0, 0]},
        ]}])),
        &files,
    );
    let fill = &layer(&made.file, "one")["fill"];
    assert_eq!(fill[0]["fit"], "contain");
    assert_eq!(fill[0]["crop"], json!([0.25, 0.25, 0.75, 0.5]));
    assert_eq!(fill[0]["asset"], fill[1]["asset"]);
    assert_eq!((fill[1].get("fit"), fill[1].get("crop")), (None, None));
    assert_eq!(made.file.assets.len(), 1);
    assert_eq!(
        notes(&made),
        ["A picture is cropped at an angle, which Zoba can't do (on one)"]
    );
}

#[test]
fn a_crop_is_what_the_box_still_shows() {
    assert_eq!(
        crop(&[1.0, 0.0, 0.0, 1.0, 0.0, 0.0]),
        Some([0.0, 0.0, 1.0, 1.0])
    );
    assert_eq!(
        crop(&[2.0, 0.0, 0.0, 2.0, 0.0, -1.0]),
        Some([0.0, 0.5, 0.5, 1.0])
    );
    // More of it than there is.
    assert_eq!(
        crop(&[0.5, 0.0, 0.0, 0.5, 0.25, 0.25]),
        Some([0.0, 0.0, 1.0, 1.0])
    );
    for odd in [
        &[1.0][..],
        &[0.0, 0.0, 0.0, 1.0, 0.0, 0.0],
        &[1.0, 0.0, 0.0, 1.0, 3.0, 0.0],
    ] {
        assert_eq!(crop(odd), None);
    }
}

#[test]
fn a_shader_is_given_what_it_names() {
    let files = Files(vec![
        ("glow.glsl", b"void main() {}".to_vec()),
        ("mark.svg", b"<svg/>".to_vec()),
    ]);
    let mut design = design(json!([{"type": "rectangle", "id": "one",
        "fill": {"type": "shader", "url": "glow.glsl", "uniforms": {"size": 4, "tint": "#FF0000", "photo": "mark.svg",
            "ink": "$ink", "behind": "pencil:background", "price": "$5", "step": "$4", "word": "$gone"}},
        "effect": {"type": "shader", "url": "glow.glsl", "enabled": false}}]));
    design["variables"] =
        json!({"ink": {"type": "color", "value": "#000"}, "4": {"type": "number", "value": 16}});
    let made = bring_with(&design, &files);
    let one = layer(&made.file, "one");
    let inputs = &one["fill"]["inputs"];
    assert_eq!(
        (&inputs["size"], &inputs["tint"], &inputs["ink"]),
        (&json!(4), &json!("#FF0000"), &json!("$ink"))
    );
    assert_eq!(inputs["behind"], "pencil:background");
    assert_eq!(inputs["price"], "$5");
    assert_eq!(inputs["step"], json!({"var": "4"}));
    assert_eq!(inputs["word"], json!({"text": "$gone"}));
    assert!(inputs["photo"].as_str().unwrap().starts_with("mark"));
    assert_eq!(one["effects"][0]["hidden"], true);
    assert!(made.report.notes.is_empty(), "{:?}", made.report);
    assert_eq!(made.file.assets.len(), 2, "the shader is kept once");
}

/// What a border becomes on a kind of node.
fn border(kind: &str, keys: Json) -> Json {
    let mut node = keys;
    node["type"] = json!(kind);
    let (layer, _) = one(node);
    layer.get("stroke").cloned().unwrap_or_default()
}

#[test]
fn a_border_needs_a_paint_and_a_width() {
    let thin = json!({"paint": "#000000", "width": 1, "align": "center"});
    assert_eq!(
        border("rectangle", json!({"stroke": "#000", "strokeWidth": 1})),
        thin
    );
    for nothing in [
        json!({"stroke": "#000"}),
        json!({"stroke": "#000", "strokeWidth": 0}),
        json!({"strokeWidth": 2}),
        json!({"stroke": [], "strokeWidth": 2}),
        json!({"stroke": "#000", "strokeWidth": {"top": 0}}),
    ] {
        assert_eq!(
            border("rectangle", nothing.clone()),
            json!(null),
            "{nothing}"
        );
    }
    assert_eq!(
        border(
            "frame",
            json!({"stroke": ["#000", "#FFF"], "strokeWidth": {"top": 1, "left": 3}, "strokeAlignment": "inner",
            "strokeLinecap": "round", "strokeLinejoin": "bevel", "strokeDash": [4, 2]})
        ),
        json!({"paint": ["#000000", "#FFFFFF"], "width": [1, 0, 0, 3], "dash": [4, 2], "cap": "round", "join": "bevel"})
    );
    // Other shapes have the same width all the way round: the widest.
    let round = border(
        "ellipse",
        json!({"stroke": "#000", "strokeWidth": {"top": 1, "left": 3}, "strokeAlignment": "outer", "strokeLinecap": "odd"}),
    );
    assert_eq!(
        round,
        json!({"paint": "#000000", "width": 3, "align": "outside"})
    );
}

fn effects(effect: Json) -> (Json, Vec<String>) {
    let (layer, notes) = one(json!({"type": "rectangle", "effect": effect}));
    (layer.get("effects").cloned().unwrap_or_default(), notes)
}

#[test]
fn effects_are_measured_the_way_css_does() {
    let (all, notes) = effects(json!([
        {"type": "blur", "radius": 8},
        {"type": "background_blur", "radius": 20},
        {"type": "shadow", "offset": {"x": 1, "y": 2}, "blur": 3, "spread": 4, "color": "#00000020", "blendMode": "multiply"},
        {"type": "shadow", "shadowType": "inner", "enabled": false},
        {"type": "glass", "refraction": 0.5, "depth": 10, "blur": 4, "tint": "#FFFFFF20"},
        {"type": "glass"},
        {"type": "rainbow"},
        3,
    ]));
    assert_eq!(
        all,
        json!([
            {"effect": "blur", "radius": 4},
            {"effect": "backdrop-blur", "radius": 10},
            {"effect": "shadow", "x": 1, "y": 2, "blur": 3, "spread": 4, "color": "#00000020", "blend": "multiply"},
            {"effect": "shadow", "color": "#000000", "inner": true, "hidden": true},
            {"effect": "glass", "refraction": 0.5, "depth": 10, "blur": 2, "tint": "#FFFFFF20"},
            {"effect": "glass"},
        ])
    );
    assert_eq!(
        notes,
        ["An effect is of a kind Zoba doesn't know, so it was left out (on one)"]
    );
}
