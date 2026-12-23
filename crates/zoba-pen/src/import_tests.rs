//
//  Zoba
//  import_tests.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for whole designs: a use of a component has to look exactly like the
//! same component written out by hand.

#![allow(
    clippy::unwrap_used,
    clippy::needless_pass_by_value,
    reason = "tests may be blunt"
)]

use std::collections::BTreeMap;

use proptest::prelude::*;
use serde_json::{Value as Json, json};
use zoba_doc::Node;
use zoba_file::Path;

use crate::testing::{bring, drawn, layer, notes};

#[test]
fn a_whole_design_comes_across() {
    let made = bring(json!([
        {"type": "page", "id": "p1", "name": "Screens", "children": [
            {"type": "frame", "id": "home", "name": "Home", "x": 40, "y": 0, "width": 402, "height": 874, "fill": "#FFF", "layout": "vertical",
                "children": [{"type": "text", "id": "hello", "content": "Hello", "fill": "#000"}]},
        ]},
        {"type": "page", "id": "p2", "name": "Parts", "children": []},
    ]));
    assert_eq!(&*made.file.header.name, "Test");
    let pages: Vec<_> = made
        .file
        .pages
        .iter()
        .map(|page| (&*page.page.name, page.layers.len()))
        .collect();
    assert_eq!(pages, [("Screens", 2), ("Parts", 0)]);
    assert_eq!(layer(&made.file, "home")["layout"], "column");
    let home = &drawn(&made.file)[0];
    assert_eq!(
        (home.rect.x, home.rect.w, home.children[0].rect.w),
        (40.0, 402.0, 35.0)
    );
}

#[test]
fn bringing_it_in_twice_gives_the_same_file() {
    let design =
        json!([{"type": "frame", "id": "a", "children": [{"type": "text", "content": "no id"}]}]);
    let written = |made: &crate::Import| zoba_file::write(&made.file);
    assert_eq!(written(&bring(design.clone())), written(&bring(design)));
}

/// What some keys of a node can be. Those that turn it are only used outside
/// of changes, where a size can always be worked out. So is what a frame falls
/// back on when a use hides everything in it.
fn keys(kind: &'static str) -> BoxedStrategy<Json> {
    let color = prop_oneof![Just("#FF0000"), Just("#00FF0080"), Just("#123456")];
    let size = prop_oneof![
        3 => (1_u32..80).prop_map(|size| json!(size)),
        1 => Just(json!("fill_container")),
        1 => Just(json!("fit_content")),
        1 => (1_u32..80).prop_map(|size| json!(format!("fill_container({size})"))),
    ];
    let shared = (
        proptest::option::weighted(0.4, color.clone()),
        proptest::option::weighted(0.2, 0_u32..=4),
        proptest::option::weighted(0.15, any::<bool>()),
        proptest::option::weighted(0.5, size.clone()),
        proptest::option::weighted(0.5, size),
        proptest::option::weighted(0.2, (0_i32..50, 0_i32..50)),
        proptest::option::weighted(0.1, any::<bool>()),
    );
    let border = (
        proptest::option::weighted(0.2, color),
        proptest::option::weighted(0.2, 0_u32..4),
        proptest::option::weighted(
            0.1,
            prop_oneof![Just("inner"), Just("outer"), Just("center")],
        ),
    );
    let own = (
        proptest::option::weighted(
            0.4,
            prop_oneof![Just("none"), Just("vertical"), Just("horizontal")],
        ),
        proptest::option::weighted(0.3, 0_u32..12),
        proptest::option::weighted(
            0.3,
            prop_oneof![
                Just("start"),
                Just("center"),
                Just("end"),
                Just("space_between")
            ],
        ),
        proptest::option::weighted(0.5, "[a-z]{1,8}( [a-z]{1,8})?"),
        proptest::option::weighted(
            0.3,
            prop_oneof![
                Just("auto"),
                Just("fixed-width"),
                Just("fixed-width-height")
            ],
        ),
        proptest::option::weighted(0.3, 8_u32..30),
    );
    (shared, border, own)
        .prop_map(move |(shared, border, own)| {
            let mut keys = json!({});
            let mut put = |key: &str, json: Option<Json>| {
                if let Some(json) = json {
                    keys[key] = json;
                }
            };
            put("fill", shared.0.map(Json::from));
            put(
                "opacity",
                shared.1.map(|quarters| json!(f64::from(quarters) / 4.0)),
            );
            put("enabled", shared.2.map(Json::from));
            put("width", shared.3);
            put("height", shared.4);
            put("x", shared.5.map(|(x, _)| json!(x)));
            put("y", shared.5.map(|(_, y)| json!(y)));
            put(
                "layoutPosition",
                shared
                    .6
                    .map(|is_free| json!(if is_free { "absolute" } else { "auto" })),
            );
            if kind != "text" {
                put("stroke", border.0.map(Json::from));
                put("strokeWidth", border.1.map(Json::from));
                put("strokeAlignment", border.2.map(Json::from));
            }
            if kind == "frame" {
                put("layout", own.0.map(Json::from));
                put("gap", own.1.map(Json::from));
                put("justifyContent", own.2.map(Json::from));
            }
            if kind == "text" {
                put("content", own.3.map(Json::from));
                put("textGrowth", own.4.map(Json::from));
                put("fontSize", own.5.map(Json::from));
            }
            keys
        })
        .boxed()
}

fn leaf() -> BoxedStrategy<Json> {
    let kind = |kind: &'static str| {
        (keys(kind), -90_i32..90, any::<bool>()).prop_map(move |(mut keys, turn, is_turned)| {
            keys["type"] = json!(kind);
            if is_turned
                && kind == "rectangle"
                && keys["width"].is_number()
                && keys["height"].is_number()
            {
                keys["rotation"] = json!(turn);
                keys["x"] = json!(turn / 2);
            }
            keys
        })
    };
    prop_oneof![kind("rectangle"), kind("text"), kind("ellipse")].boxed()
}

fn frame() -> BoxedStrategy<Json> {
    let holder = |inside: BoxedStrategy<Json>| {
        (keys("frame"), proptest::collection::vec(inside, 0..4)).prop_map(|(mut keys, children)| {
            keys["type"] = json!("frame");
            keys["children"] = json!(children);
            keys
        })
    };
    let inner = holder(leaf()).boxed();
    holder(prop_oneof![2 => leaf(), 1 => inner].boxed()).boxed()
}

/// Gives everything in a node an ID, and lists them with their kinds.
fn name_all(node: &mut Json, prefix: &str, named: &mut Vec<(String, String)>) {
    let id = format!("{prefix}{}", named.len());
    node["id"] = json!(id);
    named.push((id, node["type"].as_str().unwrap().to_owned()));
    if let Some(Json::Array(children)) = node.get_mut("children") {
        for child in children {
            name_all(child, prefix, named);
        }
    }
}

/// What to change about a part: some keys, its children, or all of it.
#[derive(Clone, Debug)]
enum Change {
    Keys(BTreeMap<&'static str, Json>),
    Children(Vec<Json>),
    Instead(Json),
}

fn change() -> BoxedStrategy<(prop::sample::Index, Change)> {
    let keys = ["rectangle", "text", "ellipse", "frame"].map(keys);
    let keys = keys.prop_map(|[rectangle, text, ellipse, frame]| {
        Change::Keys(BTreeMap::from([
            ("rectangle", rectangle),
            ("text", text),
            ("ellipse", ellipse),
            ("frame", frame),
        ]))
    });
    let change = prop_oneof![
        4 => keys,
        1 => proptest::collection::vec(leaf(), 0..3).prop_map(Change::Children),
        1 => prop_oneof![leaf(), frame()].prop_map(Change::Instead),
    ];
    (any::<prop::sample::Index>(), change).boxed()
}

/// Lays some keys over a node's.
fn merge(node: &mut Json, keys: &Json) {
    let keys = keys.as_object().unwrap().clone();
    node.as_object_mut().unwrap().extend(keys);
}

fn part<'n>(node: &'n mut Json, id: &str) -> Option<&'n mut Json> {
    if node["id"] == id {
        return Some(node);
    }
    let children = node.get_mut("children")?.as_array_mut()?;
    children.iter_mut().find_map(|child| part(child, id))
}

/// A use of a component with some changes, and the same thing without one.
fn both_ways(
    component: &Json,
    own: &Json,
    changes: &[(prop::sample::Index, Change)],
    prefix: &str,
) -> (Json, Json) {
    let mut component = component.clone();
    let mut named = Vec::new();
    name_all(&mut component, prefix, &mut named);
    let mut written = component.clone();
    merge(&mut written, own);
    let mut descendants = json!({});
    let mut done: Vec<String> = Vec::new();
    for (at, (index, change)) in changes.iter().enumerate() {
        let (id, kind) = index.get(&named);
        // A part inside another that is replaced isn't there any more, and
        // each is changed once.
        let is_root = *id == named[0].0;
        if done.contains(id) || (is_root && !matches!(change, Change::Keys(_))) {
            continue;
        }
        let Some(target) = part(&mut written, id) else {
            continue;
        };
        let mut new = Vec::new();
        match change {
            Change::Keys(keys) => {
                let mut keys = keys[kind.as_str()].clone();
                if is_root {
                    // Where it is comes from the use.
                    for key in ["x", "y", "layoutPosition"] {
                        keys.as_object_mut().unwrap().shift_remove(key);
                    }
                }
                merge(target, &keys);
                descendants[id] = keys;
            }
            Change::Children(children) if kind == "frame" => {
                let mut children = json!(children);
                for child in children.as_array_mut().unwrap() {
                    name_all(child, &format!("{prefix}new{at}x"), &mut new);
                }
                target["children"] = children.clone();
                descendants[id] = json!({"children": children});
            }
            Change::Children(_) => continue,
            Change::Instead(instead) => {
                let mut instead = instead.clone();
                name_all(&mut instead, &format!("{prefix}new{at}x"), &mut new);
                *target = instead.clone();
                descendants[id] = instead;
            }
        }
        done.push(id.clone());
    }
    let mut user =
        json!({"type": "ref", "id": "use", "ref": named[0].0, "descendants": descendants});
    merge(&mut user, own);
    component["reusable"] = json!(true);
    // Changes have to be made to what is there: those inside something that
    // was replaced later are gone in both.
    (json!([component, user]), written)
}

/// What there is to see of a node: not its name, or how its place was asked
/// for.
fn seen(node: &Node) -> Node {
    Node {
        shape: node.shape.clone(),
        rotate: node.rotate,
        flip: node.flip,
        opacity: node.opacity,
        clip: node.clip,
        fills: node.fills.clone(),
        borders: node.borders.clone(),
        effects: node.effects.clone(),
        radius: node.radius,
        rect: node.rect,
        children: node.children.iter().map(seen).collect(),
        ..Node::new(
            Path::from(crate::ids::zoba_id("x")),
            "",
            zoba_doc::Shape::Frame,
        )
    }
}

proptest! {
    #![proptest_config(zoba_file::testing::config(1500))]

    #[test]
    fn a_use_looks_like_its_component_written_out(
        component in frame(),
        own in keys("frame"),
        changes in proptest::collection::vec(change(), 0..5),
    ) {
        let mut own = own;
        for (key, value) in [("x", json!(7)), ("y", json!(9))] {
            own[key] = value;
        }
        own.as_object_mut().unwrap().shift_remove("layoutPosition");
        let (used, mut written) = both_ways(&component, &own, &changes, "n");
        let used = bring(used);
        // The one thing that can't be brought in as it was is reported.
        prop_assume!(notes(&used).iter().all(|note| !note.starts_with("It turns a layout")));
        name_all(&mut written, "w", &mut Vec::new());
        let written = bring(json!([written]));
        // One that is hidden isn't there at all.
        let used = drawn(&used.file).iter().skip(usize::from(component["enabled"] != json!(false))).map(seen).collect::<Vec<_>>();
        let written = drawn(&written.file).iter().map(seen).collect::<Vec<_>>();
        prop_assert_eq!(used, written);
    }

    #[test]
    fn any_design_can_be_brought_in(nodes in proptest::collection::vec(prop_oneof![leaf(), frame()], 0..5)) {
        let made = bring(json!(nodes));
        drawn(&made.file);
        let text = zoba_file::write(&made.file);
        let again = zoba_file::read(&text).unwrap();
        prop_assert!(again.problems.is_empty(), "{:?}", again.problems);
        prop_assert_eq!(zoba_file::write(&again.file), text);
    }
}
