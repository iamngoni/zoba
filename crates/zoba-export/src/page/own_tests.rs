//
//  Zoba
//  own_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for the styles of layers by themselves.

use proptest::prelude::*;
use serde_json::{Value as Json, json};
use zoba_doc::Document;
use zoba_file::testing::{config, file};

use super::*;
use crate::testing::{look_at, paths, themed, view};

/// The styles of some layers of a design, line by line.
fn said(layers: &[Json], asked: &[&str]) -> Vec<String> {
    let view = view(layers);
    let (text, _) = styles(&view, &paths(asked), &Look::default()).unwrap();
    text.lines().map(str::to_owned).collect()
}

/// A card in a row, which fills it, with keys of its own.
fn card(keys: &Json) -> Vec<Json> {
    let mut card = json!({"id": "card0001", "type": "frame", "name": "Card", "w": "fill", "h": 80,
        "layout": "column", "gap": 8, "padding": 16, "radius": 12, "fill": "#FFFFFF",
        "children": [{"id": "title001", "type": "text", "name": "Title */", "text": "Rent", "size": 14, "weight": 600}]});
    let own = card.as_object_mut().unwrap();
    own.extend(keys.as_object().unwrap().clone());
    vec![
        json!({"id": "row00001", "type": "frame", "name": "Row", "w": 400, "layout": "row", "children": [card]}),
    ]
}

fn border(stroke: &Json) -> Vec<String> {
    let all = said(&card(&json!({"stroke": stroke})), &["card0001"]);
    let is_it = |line: &String| {
        line.starts_with("border") && !line.starts_with("border-radius")
            || line.starts_with("outline")
            || line.contains("shadow")
    };
    all.into_iter().filter(is_it).collect()
}

#[test]
fn a_layer_says_what_it_is_in_its_place() {
    let all = said(&card(&json!({"stroke": "#EEEEEE"})), &["card0001"]);
    assert_eq!(
        all,
        [
            "display: flex;",
            "flex-direction: column;",
            "gap: 8px;",
            "flex: 1;",
            "height: 80px;",
            "padding: 16px;",
            "background: #FFFFFF;",
            "border: 1px solid #EEEEEE;",
            "border-radius: 12px;",
        ]
    );
    let free = json!({"id": "home0001", "type": "frame", "w": 90, "h": 90, "layout": "free",
        "children": [{"id": "dot00001", "type": "ellipse", "x": 5, "y": 7, "w": 9, "h": 9, "fill": "#FF0000"}]});
    assert_eq!(
        said(&[free], &["dot00001"]),
        [
            "position: absolute;",
            "top: 7px;",
            "left: 5px;",
            "width: 9px;",
            "height: 9px;",
            "background: #FF0000;",
            "border-radius: 50%;"
        ]
    );
}

#[test]
fn a_border_is_a_border() {
    assert_eq!(
        border(&json!({"paint": "#EEE", "width": 2})),
        ["border: 2px solid #EEEEEE;"]
    );
    assert_eq!(
        border(&json!({"paint": "#EEE", "width": [0, 0, 1, 0]})),
        ["border-bottom: 1px solid #EEEEEE;"]
    );
    assert_eq!(
        border(&json!({"paint": "#EEE", "width": [0, 1]})),
        ["border: 0 solid #EEEEEE;", "border-width: 0 1px;"]
    );
    // One outside takes no room.
    assert_eq!(
        border(&json!({"paint": "#EEE", "width": 1, "align": "outside"})),
        ["outline: 1px solid #EEEEEE;"]
    );
    assert_eq!(
        border(&json!({"paint": "#EEE", "width": 1, "dash": [6, 4]})),
        ["border: 1px dashed #EEEEEE;"]
    );
    assert_eq!(
        border(&json!({"paint": "#EEE", "width": 2, "dash": [0, 4], "cap": "round"})),
        ["border: 2px dotted #EEEEEE;"]
    );
    // Two of them, or one with a gradient, lie over the layer.
    let two = json!([{"paint": "#EEE", "width": 1}, {"paint": "#CCC", "width": 3}]);
    assert!(
        border(&two)[0].starts_with("box-shadow: inset 0 0 0 3px #CCCCCC"),
        "{:?}",
        border(&two)
    );
    let gradient = json!({"paint": "linear-gradient(#FF0000, #0000FF)", "width": 2});
    let all = said(&card(&json!({"stroke": gradient})), &["card0001"]);
    assert!(all.contains(&"&::before {".to_owned()), "{all:?}");
    assert!(all.contains(&"  content: \"\";".to_owned()) && all.last().unwrap() == "}");
}

#[test]
fn several_are_told_apart_by_their_names() {
    let all = said(&card(&json!({})), &["title001", "card0001"]);
    assert_eq!(all[0], "/* Title * / */");
    assert!(all.contains(&"font-weight: 600;".to_owned()), "{all:?}");
    let card = all.iter().position(|line| line == "/* Card */").unwrap();
    assert_eq!((&*all[card - 1], &*all[card + 1]), ("", "display: flex;"));
}

#[test]
fn parts_of_components_and_of_drawings_have_their_own() {
    let chip = json!({"id": "chip0001", "type": "frame", "component": true, "name": "Chip", "layout": "row",
        "padding": 4, "children": [{"id": "label001", "type": "text", "text": "New", "fill": "#111111"}]});
    let used = json!({"id": "first001", "type": "use", "of": "chip0001", "override": {"label001": {"fill": "#222222"}}});
    let all = said(&[chip, used], &["first001/label001"]);
    assert!(all.contains(&"color: #222222;".to_owned()), "{all:?}");
    // A group of shapes is one drawing on a page.
    let star = json!({"id": "group001", "type": "group", "children": [
        {"id": "shape001", "type": "polygon", "w": 20, "h": 20, "fill": "#FF0000"},
        {"id": "box00001", "type": "rect", "x": 30, "w": 20, "h": 20, "fill": "#00FF00", "radius": 4}]});
    let all = said(&[star], &["box00001"]);
    assert!(all.contains(&"background: #00FF00;".to_owned()), "{all:?}");
}

#[test]
fn variables_go_by_their_names() {
    let doc = themed(
        &json!({"mode": ["light", "dark"]}),
        &json!({"ink": {"light": "#111111", "dark": "#EEEEEE"}, "line": 2}),
        &[
            json!({"id": "card0001", "type": "frame", "w": 10, "h": 10, "fill": "$ink",
            "stroke": {"paint": "$ink", "width": "$line"}, "effects": [{"effect": "backdrop-blur", "radius": 8}]}),
        ],
    );
    let (text, _) = styles(&look_at(&doc), &paths(&["card0001"]), &Look::default()).unwrap();
    assert!(
        text.contains("background: var(--ink);\nborder: var(--line) solid var(--ink);\n"),
        "{text}"
    );
    assert!(
        text.contains("-webkit-backdrop-filter: blur(8px);\nbackdrop-filter: blur(8px);\n"),
        "{text}"
    );
}

#[test]
fn what_is_not_there_is_said() {
    let mut layers = card(&json!({}));
    layers.push(json!({"id": "h1dden01", "type": "rect", "w": 5, "h": 5, "hidden": true}));
    let view = view(&layers);
    let why = |asked: &[&str]| {
        styles(&view, &paths(asked), &Look::default())
            .unwrap_err()
            .to_string()
    };
    assert_eq!(why(&[]), "there is nothing to export");
    assert!(why(&["card0001", "h1dden01"]).ends_with("It may be hidden"));
}

proptest! {
    #![proptest_config(config(64))]

    /// Whatever is in a file, everything that shows has styles that hold
    /// together, and the same ones whoever else is asked for.
    #[test]
    fn anything_that_shows_has_styles(file in file(14)) {
        let view = look_at(&Document::from_file(file));
        let (mut all, mut count) = (Vec::new(), 0);
        for page in view.doc().pages() {
            for top in view.doc().children(&page.id.into()) {
                if let Some(laid) = view.top(*top) {
                    laid.node.walk(&mut |node| all.push(node.path.clone()));
                }
            }
        }
        for layer in &all {
            let own = std::slice::from_ref(layer);
            // What stands in for something that is missing says nothing.
            let Ok((text, _)) = styles(&view, own, &Look::default()) else {
                prop_assert_eq!(styles(&view, own, &Look::default()), Err(CantMake::Nothing));
                continue;
            };
            prop_assert!(!text.contains("NaN") && !text.contains("inf"), "{}", text);
            for line in text.lines() {
                let is_whole = line.is_empty() || line == "}" || line.ends_with(" {") || line.ends_with(';') && line.contains(": ");
                prop_assert!(is_whole, "{line:?}");
            }
            count += 1;
        }
        let together = styles(&view, &all, &Look::default());
        prop_assert!(together.is_ok_and(|(text, _)| !text.is_empty()) || count == 0);
    }
}
