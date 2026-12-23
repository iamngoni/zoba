//
//  Zoba
//  build_tests.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for uses of components, and for the files they end up in.

#![allow(
    clippy::unwrap_used,
    clippy::needless_pass_by_value,
    reason = "tests may be blunt"
)]

use serde_json::{Value as Json, json};

use super::*;
use crate::testing::{Files, bring, bring_with, design, drawn, layer, notes};

/// A component with a title and a list, and a use of it.
fn card(more: Json) -> crate::Import {
    let mut user = json!({"type": "ref", "id": "use", "ref": "card", "x": 0, "y": 0});
    user.as_object_mut()
        .unwrap()
        .extend(more.as_object().unwrap().clone());
    bring(json!([
        {"type": "frame", "id": "card", "reusable": true, "name": "Card", "layout": "vertical", "gap": 4, "fill": "#FFF",
            "width": 100, "opacity": 0.5, "children": [
            {"type": "text", "id": "title", "content": "Rent", "fill": "#000", "fontSize": 20},
            {"type": "frame", "id": "list", "layout": "vertical", "children": [
                {"type": "rectangle", "id": "row", "width": 10, "height": 10, "stroke": "#111", "strokeWidth": 1},
                {"type": "rectangle", "id": "end", "width": 10, "height": 4},
            ]},
        ]},
        user,
    ]))
}

fn id(name: &str) -> String {
    zoba_id(name).to_string()
}

#[test]
fn a_use_says_only_what_is_different() {
    let made = card(json!({}));
    assert_eq!(layer(&made.file, "use"), json!({"of": id("card")}));
    let made = card(json!({"name": "Mine", "width": 200, "gap": 4, "fill": ["#FFF", "#0001"]}));
    assert_eq!(
        layer(&made.file, "use"),
        // The gap is what the component has, but it was said.
        json!({"name": "Mine", "w": 200, "of": id("card"), "gap": 4, "fill": ["#FFFFFF", "#00000011"]})
    );
    assert!(made.report.notes.is_empty());
}

#[test]
fn a_use_can_undo_what_its_component_says() {
    let made = card(
        json!({"opacity": 1, "fill": [], "layout": "none", "descendants": {"row": {"strokeWidth": 0}}}),
    );
    let user = layer(&made.file, "use");
    assert_eq!(
        (&user["opacity"], &user["fill"], &user["layout"]),
        (&json!(1), &json!([]), &json!("free"))
    );
    assert_eq!(user["override"][id("row")], json!({"stroke": []}));
}

#[test]
fn a_part_is_changed_by_what_it_says() {
    let made = card(json!({"descendants": {
        "title": {"content": "Water", "fontSize": 20},
        "row": {"stroke": "#F00"},
        "card": {"gap": 12},
        "gone": {"content": "?"},
    }}));
    let user = layer(&made.file, "use");
    assert_eq!(user["gap"], 12, "its outermost layer is the use itself");
    let parts = &user["override"];
    assert_eq!(parts[id("title")], json!({"text": "Water", "size": 20}));
    assert_eq!(
        parts[id("row")]["stroke"],
        json!({"paint": "#FF0000", "width": 1, "align": "center"})
    );
    assert_eq!(
        notes(&made),
        ["It changes a part its component doesn't have, which does nothing (on use)"]
    );
}

#[test]
fn a_part_can_be_given_other_children() {
    let made = card(json!({"descendants": {"list": {"gap": 2, "children": [
        {"type": "text", "id": "new", "content": "Mine", "width": "fill_container", "textGrowth": "fixed-width"},
    ]}}}));
    assert_eq!(layer(&made.file, "new")["w"], "fill");
    let user = drawn(&made.file).remove(1);
    let list = &user.children[1];
    assert_eq!(list.children.len(), 1);
    assert_eq!(list.children[0].path.last().to_string(), id("new"));
    assert_eq!(
        layer(&made.file, "use")["override"][id("list")],
        json!({"gap": 2})
    );

    // No children at all is written as hiding the ones the component has.
    let made = card(json!({"descendants": {"list": {"children": []}}}));
    let hidden = json!({"hidden": true});
    assert_eq!(
        layer(&made.file, "use")["override"],
        json!({(id("end")): hidden, (id("row")): hidden})
    );
    assert!(drawn(&made.file)[1].children[1].children.is_empty());
}

#[test]
fn another_layer_can_take_the_place_of_a_part() {
    let made = card(
        json!({"descendants": {"list": {"type": "ellipse", "id": "dot", "width": "fill_container", "height": 8, "fill": "#F00"}}}),
    );
    let dot = layer(&made.file, "dot");
    assert_eq!(dot["replaces"], format!("{}/{}", id("use"), id("list")));
    assert_eq!(dot["w"], "fill", "it is in the layout the part was in");
    let user = drawn(&made.file).remove(1);
    assert!(matches!(
        user.children[1].shape,
        zoba_doc::Shape::Ellipse { .. }
    ));
}

#[test]
fn a_use_can_hold_children_of_its_own() {
    let made =
        card(json!({"children": [{"type": "rectangle", "id": "only", "width": 5, "height": 5}]}));
    let user = drawn(&made.file).remove(1);
    let paths: Vec<_> = user
        .children
        .iter()
        .map(|child| child.path.last().to_string())
        .collect();
    assert_eq!(paths, [id("only")]);
}

#[test]
fn a_use_inside_a_component_can_be_changed_and_swapped() {
    let made = bring(json!([
        {"type": "text", "id": "home", "reusable": true, "content": "home", "fill": "#000"},
        {"type": "text", "id": "away", "reusable": true, "content": "away", "fill": "#00F", "fontSize": 30},
        {"type": "frame", "id": "bar", "reusable": true, "children": [
            {"type": "ref", "id": "one", "ref": "home"}, {"type": "ref", "id": "two", "ref": "home"},
        ]},
        {"type": "ref", "id": "use", "ref": "bar", "descendants": {"one": {"ref": "away"}, "two": {"fill": "#F00"}}},
    ]));
    let parts = layer(&made.file, "use")["override"].clone();
    assert_eq!(parts[id("one")], json!({"of": id("away")}));
    assert_eq!(parts[id("two")], json!({"fill": "#FF0000"}));
}

#[test]
fn a_part_that_is_turned_is_reported() {
    let made =
        card(json!({"descendants": {"title": {"layoutPosition": "absolute", "rotation": 30}}}));
    assert_eq!(
        notes(&made),
        ["A part of it is turned, and may be a little out of place (on use)"]
    );
}

#[test]
fn a_variant_says_which_one_it_is() {
    let made = bring(json!([
        {"type": "variants", "id": "set", "reusable": {"size": ["s", "l"]}, "children": [
            {"type": "frame", "id": "small", "reusable": {"size": "s"}, "gap": 2},
            {"type": "frame", "id": "large", "reusable": {"size": "l"}, "gap": 9},
        ]},
        {"type": "ref", "id": "use", "ref": "set", "variant": {"size": "l"}},
    ]));
    let set = layer(&made.file, "set");
    assert_eq!(set["variants"], json!({"size": ["s", "l"]}));
    let large = layer(&made.file, "large");
    assert_eq!(
        (&large["component"], &large["variant"]),
        (&json!(true), &json!({"size": "l"}))
    );
    let user = layer(&made.file, "use");
    assert_eq!(
        (&user["of"], &user["variant"]),
        (&json!(id("set")), &json!({"size": "l"}))
    );
    assert!(user.get("gap").is_none());
}

#[test]
fn only_what_is_used_is_kept_in_the_file() {
    let files = Files(vec![
        ("a.svg", b"<svg/>".to_vec()),
        ("b.svg", b"<svg id='b'/>".to_vec()),
    ]);
    let made = bring_with(
        &design(json!([
            {"type": "frame", "id": "card", "reusable": true, "fill": {"type": "image", "url": "a.svg"}},
            {"type": "ref", "id": "use", "ref": "card", "fill": {"type": "image", "url": "b.svg"}},
        ])),
        &files,
    );
    assert_eq!(made.file.assets.len(), 2);
}

#[test]
fn a_file_goes_beside_the_one_it_came_from() {
    assert_eq!(to_zob("kit/ui.pen"), "kit/ui.zob");
    assert_eq!(to_zob("kit/ui.lib.pen"), "kit/ui.lib.zob");
    assert_eq!(to_zob("pencil:shadcn.lib.pen"), "shadcn.lib.zob");
    assert_eq!(to_zob("odd"), "odd.zob");
}

#[test]
fn every_key_that_feeds_another_is_known() {
    for key in [
        "name",
        "context",
        "theme",
        "enabled",
        "opacity",
        "effect",
        "rotation",
        "flipX",
        "width",
        "height",
        "fill",
        "strokeDash",
        "cornerRadius",
        "layout",
        "gap",
        "padding",
        "justifyContent",
        "alignItems",
        "clip",
        "content",
        "fontFamily",
        "fontSize",
        "weight",
        "fontStyle",
        "letterSpacing",
        "lineHeight",
        "textAlign",
        "textAlignVertical",
        "underline",
        "strikethrough",
        "href",
        "library",
        "icon",
        "geometry",
        "viewBox",
        "fillRule",
        "innerRadius",
        "sweepAngle",
        "polygonCount",
        "scriptUri",
        "inputs",
        "url",
        "deviceId",
        "zoom",
        "scrollX",
    ] {
        assert_eq!(feeds(key).len(), 1, "{key}");
    }
    assert!(feeds("placeholder").is_empty());
}
