//
//  Zoba
//  convert_tests.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for what a layer says about itself.

#![allow(
    clippy::unwrap_used,
    clippy::needless_pass_by_value,
    reason = "tests may be blunt"
)]

use super::*;
use crate::testing::{bring, layer, notes, one};

/// What a node becomes, when there is nothing to say about it.
fn quiet(node: Json) -> Json {
    let (layer, notes) = one(node);
    assert!(notes.is_empty(), "{notes:?}");
    layer
}

#[test]
fn every_kind_has_a_kind_of_its_own() {
    let kinds = [
        ("frame", Kind::Frame),
        ("variants", Kind::Frame),
        ("group", Kind::Group),
        ("rectangle", Kind::Rect),
        ("ellipse", Kind::Ellipse),
        ("polygon", Kind::Polygon),
        ("path", Kind::Path),
        ("text", Kind::Text),
        ("icon", Kind::Icon),
        ("ref", Kind::Use),
        ("script", Kind::Script),
        ("browser", Kind::Web),
        ("note", Kind::Note),
    ];
    for (pen, zoba) in kinds {
        assert_eq!(kind(pen), Some(zoba));
    }
    let made = bring(
        json!([{"type": "hologram", "id": "a", "name": "Odd one"}, {"type": "group", "id": "b"}]),
    );
    assert_eq!(made.file.pages[0].layers.len(), 1);
    assert_eq!(
        notes(&made),
        ["Zoba has nothing like a `hologram`, so it was left out (on Odd one)"]
    );
}

#[test]
fn what_every_layer_can_say_comes_across() {
    assert_eq!(
        quiet(
            json!({"type": "rectangle", "name": "Card", "context": "Holds a bill",
            "theme": {"mode": "dark"}, "enabled": false, "opacity": 0.5, "width": 10, "height": 20,
            "x": 4, "y": 5, "placeholder": true, "metadata": {"type": "mine"}, "cornerRadius": [1, 2, 3, 4]})
        ),
        json!({"name": "Card", "x": 4, "y": 5, "w": 10, "h": 20, "about": "Holds a bill", "theme": {"mode": "dark"},
            "hidden": true, "opacity": 0.5, "radius": [1, 2, 3, 4], "pen": {"metadata": {"type": "mine"}}})
    );
    assert_eq!(quiet(json!({"type": "rectangle", "opacity": 7})), json!({}));
}

#[test]
fn a_frame_arranges_what_is_in_it() {
    let frame = |more: Json| {
        let mut node = json!({"type": "frame", "width": 10, "height": 10});
        node.as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        let mut layer = quiet(node);
        for key in ["w", "h"] {
            layer.as_object_mut().unwrap().shift_remove(key);
        }
        layer
    };
    assert_eq!(frame(json!({})), json!({"layout": "row"}));
    assert_eq!(frame(json!({"layout": "none"})), json!({}));
    assert_eq!(
        frame(
            json!({"layout": "vertical", "gap": 8, "padding": [4, 8], "justifyContent": "space_between",
            "alignItems": "center", "clip": true, "slot": []})
        ),
        json!({"layout": "column", "gap": 8, "padding": [4, 8], "justify": "between", "align": "center", "clip": true, "slot": true})
    );
    let ideas = frame(json!({"slot": ["button"]}));
    assert_eq!(
        ideas,
        json!({"layout": "row", "slot": true, "pen": {"slot": ["button"]}})
    );
}

#[test]
fn words_pen_takes_no_notice_of_are_kept_but_do_nothing() {
    let (layer, notes) = one(
        json!({"type": "frame", "width": 5, "height": 5, "alignItems": "stretch", "borderRadius": 8}),
    );
    assert_eq!(
        layer,
        json!({"w": 5, "h": 5, "layout": "row", "pen": {"alignItems": "stretch", "borderRadius": 8}})
    );
    assert_eq!(
        notes[0],
        "`alignItems` does nothing in Pen, so it was only kept (on one)"
    );
    assert_eq!(notes.len(), 2);
    let (_, notes) = one(json!({"type": "rectangle", "cornerRadius": "round"}));
    assert!(notes[0].starts_with("A value was left out. "), "{notes:?}");
}

/// The size of a node in a frame, or of the frame.
fn sized(frame: Json, child: Json) -> [Json; 2] {
    let mut frame = frame;
    let mut child = child;
    frame["type"] = json!("frame");
    frame["id"] = json!("frame");
    child["id"] = json!("child");
    frame["children"] = json!([child]);
    let made = bring(json!([frame]));
    ["frame", "child"].map(|id| {
        let layer = layer(&made.file, id);
        json!([layer.get("w"), layer.get("h")])
    })
}

#[test]
fn sizes_say_how_they_are_found() {
    let row = json!({"width": "fill_container", "height": "fit_content"});
    let [frame, child] = sized(
        row.clone(),
        json!({"type": "rectangle", "width": "fill_container", "height": 20}),
    );
    assert_eq!(frame, json!([0, null]), "there is nothing for it to fill");
    assert_eq!(child, json!(["fill", 20]));

    // Children that fill it can't say how big it is, so what it falls back
    // on counts.
    let filled =
        json!({"type": "rectangle", "width": "fill_container(80)", "height": "fill_container"});
    let [frame, _] = sized(
        json!({"width": "fit_content(200)", "height": "fit_content"}),
        filled.clone(),
    );
    assert_eq!(frame, json!([200, null]));

    // Without a layout around it, a node can't fill anything.
    let [frame, child] = sized(
        json!({"layout": "none", "width": 50, "height": 50}),
        filled.clone(),
    );
    assert_eq!((frame, child), (json!([50, 50]), json!([80, 0])));
    let mut free = filled;
    free["layoutPosition"] = json!("absolute");
    let [frame, child] = sized(json!({}), free);
    assert_eq!((frame, child), (json!([null, null]), json!([80, 0])));

    let hidden = json!({"type": "rectangle", "width": 5, "height": 5, "enabled": false});
    assert_eq!(sized(json!({}), hidden.clone())[0], json!([null, null]));
    // Here it would still be as big as its padding, and in Pen it isn't.
    for padding in [json!(8), json!([0, 4])] {
        let padded = json!({"padding": padding});
        assert_eq!(sized(padded, hidden.clone())[0], json!([0, 0]));
    }
    let open = json!({"padding": 0, "layout": "none"});
    assert_eq!(sized(open, hidden)[0], json!([0, 0]), "it would hug them");
    let text = json!({"type": "text", "content": "Rent", "width": "fill_container"});
    assert_eq!(
        sized(json!({}), text)[0],
        json!([null, null]),
        "its width does nothing"
    );
    let narrow = json!({"type": "text", "content": "Rent", "width": "fill_container", "textGrowth": "fixed-width"});
    assert_eq!(sized(json!({"padding": 1}), narrow)[0], json!([0, null]));
    let boxed = json!({"type": "text", "content": "Rent", "width": 10, "height": "fill_container", "textGrowth": "fixed-width-height"});
    assert_eq!(sized(json!({"padding": 1}), boxed)[0], json!([null, 0]));
    assert_eq!(
        quiet(json!({"type": "frame"})),
        json!({"layout": "row"}),
        "an empty one hugs nothing"
    );
    assert_eq!(
        quiet(json!({"type": "ellipse", "width": "wide", "height": true})),
        json!({})
    );
}

#[test]
fn text_is_as_big_as_it_says_only_when_it_grows_that_way() {
    let text = |growth: Json| {
        quiet(
            json!({"type": "text", "content": "Rent", "width": 100, "height": 40, "textGrowth": growth, "fill": "#000"}),
        )
    };
    let size = |layer: Json| json!([layer.get("w"), layer.get("h")]);
    assert_eq!(size(text(json!("auto"))), json!([null, null]));
    assert_eq!(size(text(json!("fixed-width"))), json!([100, null]));
    assert_eq!(size(text(json!("fixed-width-height"))), json!([100, 40]));
    let empty = bring(json!([{"type": "text", "id": "one", "textGrowth": "fixed-width"}]));
    assert_eq!(
        layer(&empty.file, "one"),
        json!({"w": 0, "fill": [], "size": 14})
    );
}

#[test]
fn text_keeps_its_style() {
    assert_eq!(
        quiet(
            json!({"type": "text", "content": "$ink", "fontFamily": "Barlow", "fontSize": 18, "fontWeight": "bold",
            "fontStyle": "italic", "letterSpacing": -0.5, "lineHeight": 1.4, "underline": true, "strikethrough": true,
            "href": "https://example.com", "textAlign": "center", "textAlignVertical": "middle", "fill": "#FF0000",
            "stroke": "#000", "strokeWidth": 2})
        ),
        json!({"fill": "#FF0000", "text": "$ink", "font": "Barlow", "size": 18, "weight": 700, "italic": true, "lineHeight": 1.4,
            "tracking": -0.5, "textAlign": "center", "vAlign": "middle", "underline": true, "strike": true,
            "link": "https://example.com"})
    );
}

#[test]
fn an_icon_says_where_it_is_from() {
    assert_eq!(
        quiet(
            json!({"type": "icon", "library": "phosphor", "icon": "house", "width": 16, "height": 16, "fill": "#000", "weight": 300})
        ),
        json!({"w": 16, "h": 16, "fill": "#000000", "pack": "phosphor", "icon": "house"})
    );
    let material = quiet(json!({"type": "icon", "icon": "home"}));
    assert_eq!(material["pack"], "material-rounded");
    assert_eq!(
        (&material["weight"], &material["fill"]),
        (&json!(200), &json!([]))
    );
}

#[test]
fn shapes_keep_their_outlines() {
    let arc = |more: Json| {
        let mut node = json!({"type": "ellipse"});
        node.as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        quiet(node)
    };
    assert_eq!(arc(json!({"innerRadius": 0.5})), json!({"hole": 0.5}));
    assert_eq!(
        arc(json!({"startAngle": 90, "sweepAngle": 45})),
        json!({"arc": [-90, -45]})
    );
    assert_eq!(
        arc(json!({"startAngle": 90})),
        json!({}),
        "a whole one starts nowhere"
    );
    assert_eq!(
        quiet(json!({"type": "polygon", "polygonCount": 6, "cornerRadius": 2})),
        json!({"sides": 6, "radius": 2})
    );
    assert_eq!(
        quiet(
            json!({"type": "path", "geometry": "M0 0H4V4Z", "viewBox": [0, 0, 4, 4], "fillRule": "evenodd"})
        ),
        json!({"d": "M0 0H4V4Z", "box": [0, 0, 4, 4], "rule": "evenodd"})
    );
}

#[test]
fn notes_and_web_pages_come_across() {
    assert_eq!(
        quiet(json!({"type": "note", "content": "Ask Mum"})),
        json!({"fill": "#FEE484", "text": "Ask Mum"})
    );
    assert_eq!(
        quiet(json!({"type": "note", "color": "#fff"}))["fill"],
        "#FFFFFF"
    );
    assert_eq!(
        quiet(
            json!({"type": "browser", "width": 300, "height": 200, "url": "https://example.com", "zoom": 0.5, "scrollY": 40,
            "deviceId": "phone", "stroke": "#000", "strokeWidth": 1})
        ),
        json!({"w": 300, "h": 200, "stroke": {"paint": "#000000", "width": 1, "align": "center"}, "radius": 16,
            "url": "https://example.com", "device": "phone", "zoom": 0.5, "scroll": [0, 40]})
    );
    let (_, notes) = one(json!({"type": "browser", "deviceId": "watch"}));
    assert_eq!(notes, ["Zoba has no device called `watch` (on one)"]);
}

#[test]
fn a_script_keeps_what_it_is_given() {
    let (layer, notes) = one(
        json!({"type": "script", "scriptUri": "bars.js", "clip": true, "inputs": {"count": 4, "label": "$5", "tint": "#FF0000"}}),
    );
    assert_eq!(
        layer["inputs"],
        json!({"count": 4, "label": {"text": "$5"}, "tint": "#FF0000"})
    );
    assert!(layer["asset"].as_str().unwrap().starts_with("bars"));
    assert_eq!(
        notes,
        ["A file couldn't be brought in: it isn't there (bars.js)"]
    );
}

#[test]
fn a_turned_layer_goes_where_it_looks_the_same() {
    // Pen turns it about its corner, against the clock.
    let turned = quiet(
        json!({"type": "rectangle", "x": 100, "y": 100, "width": 40, "height": 20, "rotation": 90}),
    );
    assert_eq!(
        turned,
        json!({"x": 90, "y": 70, "w": 40, "h": 20, "rotate": -90})
    );
    let flipped = quiet(
        json!({"type": "rectangle", "x": 100, "y": 100, "width": 40, "height": 20, "flipX": true}),
    );
    assert_eq!(
        flipped,
        json!({"x": 60, "y": 100, "w": 40, "h": 20, "flip": "x"})
    );
    assert_eq!(
        quiet(json!({"type": "rectangle", "flipY": true}))["flip"],
        "y"
    );
    assert_eq!(
        quiet(json!({"type": "rectangle", "flipX": true, "flipY": true, "rotation": 360}))["flip"],
        "xy"
    );
}

#[test]
fn a_layer_says_when_it_is_out_of_the_layout() {
    let made = bring(json!([{"type": "frame", "id": "row", "children": [
        {"type": "rectangle", "id": "in", "rotation": 45, "width": 1, "height": 1},
        {"type": "rectangle", "id": "kept", "x": 5, "y": 6, "width": 1, "height": 1},
        {"type": "rectangle", "id": "out", "x": 5, "y": 6, "layoutPosition": "absolute", "width": 1, "height": 1},
    ]}]));
    let layer = |id: &str| layer(&made.file, id);
    assert_eq!(layer("in"), json!({"w": 1, "h": 1, "rotate": -45}));
    // This does nothing, until a use of it turns the layout off.
    assert_eq!(layer("kept"), json!({"x": 5, "y": 6, "w": 1, "h": 1}));
    assert_eq!(
        layer("out"),
        json!({"x": 5, "y": 6, "w": 1, "h": 1, "place": "free"})
    );
}

#[test]
fn a_value_that_can_not_follow_a_variable_is_fixed() {
    let mut design = crate::testing::design(
        json!([{"type": "rectangle", "id": "one", "width": 10, "height": 10, "rotation": "$turn"}]),
    );
    design["variables"] = json!({"turn": {"type": "number", "value": 90}});
    let made = crate::testing::bring_with(&design, &crate::testing::Files::default());
    assert_eq!(layer(&made.file, "one")["rotate"], -90);
    assert_eq!(
        notes(&made),
        ["A value follows a variable in Pen, and is now fixed (on one)"]
    );
}

#[test]
fn every_key_but_a_few_can_be_undone() {
    for key in [
        Key::W,
        Key::Fill,
        Key::Rotate,
        Key::Opacity,
        Key::Weight,
        Key::Flip,
        Key::Place,
        Key::Clip,
        Key::Arc,
        Key::Scroll,
        Key::Justify,
    ] {
        assert!(plain(key).is_some(), "{key:?}");
    }
    assert_eq!(plain(Key::Name), None);
}
