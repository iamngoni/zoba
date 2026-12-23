//
//  Zoba
//  world_tests.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for components and libraries.

#![allow(
    clippy::unwrap_used,
    clippy::needless_pass_by_value,
    reason = "tests may be blunt"
)]

use serde_json::json;

use super::*;
use crate::testing::{Files, bring_with, design, drawn, layer, notes};

fn world(json: Json) -> World {
    let pen = Pen::read(json.to_string().as_bytes()).unwrap();
    World::open(pen, &Files::default(), &mut Report::default())
}

fn spot(world: &World, id: &str) -> Spot {
    world.find(0, id).unwrap()
}

#[test]
fn paths_are_followed_from_where_a_file_is() {
    assert_eq!(beside("", "a.png"), "a.png");
    assert_eq!(beside("ui.pen", "a.png"), "a.png");
    assert_eq!(beside("kit/ui.pen", "img/a.png"), "kit/img/a.png");
    assert_eq!(beside("kit/ui.pen", "./a.png"), "kit/a.png");
    assert_eq!(beside("kit/ui.pen", "../a.png"), "a.png");
    assert_eq!(beside("kit/ui.pen", "../../a.png"), "../a.png");
    assert_eq!(beside("../kit/ui.pen", "../a.png"), "../a.png");
    assert_eq!(beside("kit/ui.pen", "/fonts/a.ttf"), "/fonts/a.ttf");
    assert_eq!(
        beside("kit/ui.pen", "https://a.b/c.png"),
        "https://a.b/c.png"
    );
}

#[test]
fn a_use_of_a_set_shows_the_variant_it_asks_for() {
    let world = world(design(json!([
        {"type": "variants", "id": "set", "reusable": {"size": ["s", "l"], "tone": ["calm", "loud"]}, "children": [
            {"type": "text", "id": "label", "content": "Buttons"},
            {"type": "frame", "id": "small", "reusable": {"size": "s", "tone": "calm"}},
            {"type": "frame", "id": "large", "reusable": {"size": "l", "tone": "calm"}},
            {"type": "frame", "id": "loud", "reusable": {"size": "s", "tone": "loud"}},
        ]},
        {"type": "ref", "id": "usual", "ref": "set"},
        {"type": "ref", "id": "big", "ref": "set", "variant": {"size": "l"}},
        {"type": "ref", "id": "none", "ref": "set", "variant": {"size": "xl"}},
        {"type": "ref", "id": "lost", "ref": "gone"},
    ])));
    let shown = |id: &str| {
        let shown = world.shown(&world.raw(spot(&world, id)));
        shown.map(|shown| world.node(shown).id.clone())
    };
    assert_eq!(shown("usual").unwrap(), "small");
    assert_eq!(shown("big").unwrap(), "large");
    assert_eq!(shown("none").unwrap(), "small", "the first when none fits");
    assert_eq!(shown("lost"), None);
}

#[test]
fn a_use_draws_its_component_with_what_it_says_over_it() {
    let world = world(design(json!([
        {"type": "frame", "id": "card", "reusable": true, "gap": 4, "fill": "#000", "children": [{"type": "text", "id": "title"}]},
        {"type": "ref", "id": "blue", "ref": "card", "fill": "#00F", "descendants": {"card": {"gap": 8}}},
        {"type": "ref", "id": "again", "ref": "blue", "opacity": 0.5},
    ])));
    let again = world.drawn(&world.raw(spot(&world, "again")));
    assert_eq!(
        (&*again.kind, &again.keys["fill"], &again.keys["opacity"]),
        ("frame", &json!("#00F"), &json!(0.5))
    );
    assert_eq!(again.keys.get("reusable"), None);
    assert_eq!(again.children, [spot(&world, "title")]);
    // Naming the outermost layer is another way to say something about it.
    let blue = world.drawn(&world.raw(spot(&world, "blue")));
    assert_eq!(blue.keys["gap"], 8);
}

#[test]
fn components_that_use_each_other_end() {
    let world = world(design(json!([
        {"type": "ref", "id": "a", "ref": "b"},
        {"type": "ref", "id": "b", "ref": "a"},
    ])));
    let a = world.raw(spot(&world, "a"));
    assert_eq!(world.drawn(&a).kind, "ref");
    assert!(world.part(&a, &["x".to_owned()]).is_none());
}

#[test]
fn a_part_is_found_through_every_use_it_is_in() {
    let world = world(design(json!([
        {"type": "frame", "id": "row", "reusable": true, "children": [
            {"type": "frame", "id": "box", "children": [{"type": "text", "id": "label", "content": "a", "fontSize": 10}]},
        ]},
        {"type": "frame", "id": "list", "reusable": true, "children": [
            {"type": "ref", "id": "first", "ref": "row", "descendants": {
                "label": {"content": "b"},
                "box": {"type": "frame", "id": "crate", "children": [{"type": "text", "id": "new", "content": "n"}]},
            }},
            {"type": "ref", "id": "second", "ref": "row", "descendants": {
                "label": {"content": "c"}, "box": {"children": [{"type": "text", "id": "own", "content": "o"}]},
            }},
        ]},
        {"type": "ref", "id": "use", "ref": "list"},
        {"type": "ref", "id": "wrap", "ref": "use"},
    ])));
    let content = |user: &str, path: &str| {
        let path: Vec<_> = path.split('/').map(str::to_owned).collect();
        let found = world.part(&world.raw(spot(&world, user)), &path)?;
        let ids: Vec<_> = found
            .path
            .iter()
            .map(|spot| world.node(*spot).id.as_str())
            .collect();
        Some((
            found.raw.keys["content"].as_str()?.to_owned(),
            ids.join("/"),
        ))
    };
    let is = |words: &str, path: &str| Some((words.to_owned(), path.to_owned()));
    assert_eq!(content("use", "second/label"), is("c", "second/label"));
    // Frames on the way aren't steps, but may be named.
    assert_eq!(content("use", "second/box/label"), is("c", "second/label"));
    assert_eq!(content("wrap", "second/label"), is("c", "second/label"));
    // What stands in for a part, or was put in one, is found too.
    assert_eq!(content("use", "first/box/new"), is("n", "new"));
    assert_eq!(content("use", "second/own"), is("o", "own"));
    assert_eq!(content("use", "second/nothing"), None);
    assert_eq!(content("use", "nothing"), None);
}

/// A design that uses a library, which uses another.
fn linked() -> crate::Import {
    let mut page = design(json!([
        {"type": "ref", "id": "save", "ref": "ui:button", "x": 0, "y": 0,
            "descendants": {"label": {"content": "Save", "fill": "$ui:ink"}}},
        {"type": "rectangle", "id": "box", "width": 10, "height": 10, "fill": "$ui:ink"},
        {"type": "ref", "id": "lost", "ref": "gone:button"},
    ]));
    page["imports"] = json!({"ui": "kit/ui.pen", "gone": "gone.pen"});
    let mut ui = design(json!([
        {"type": "frame", "id": "button", "reusable": true, "fill": "$ink", "stroke": "$base:line", "strokeWidth": 2, "children": [
            {"type": "text", "id": "label", "content": "Button", "fill": "#FFF"},
            {"type": "rectangle", "id": "mark", "width": 4, "height": 4, "fill": {"type": "image", "url": "img/mark.svg"}},
        ]},
    ]));
    ui["imports"] = json!({"base": "../base.pen"});
    ui["variables"] = json!({"ink": {"type": "color", "value": "#123456"}});
    let mut base = design(json!([]));
    base["variables"] = json!({"line": {"type": "color", "value": "#ABCDEF"}});
    let files = Files(vec![
        ("kit/ui.pen", ui.to_string().into_bytes()),
        ("base.pen", base.to_string().into_bytes()),
        ("kit/img/mark.svg", b"<svg/>".to_vec()),
    ]);
    bring_with(&page, &files)
}

#[test]
fn libraries_come_along() {
    let made = linked();
    let places: Vec<_> = made
        .libraries
        .iter()
        .map(|(place, _)| place.as_str())
        .collect();
    assert_eq!(places, ["kit/ui.zob", "base.zob"]);
    let names: Vec<_> = made
        .libraries
        .iter()
        .map(|(_, file)| &*file.header.name)
        .collect();
    assert_eq!(names, ["ui", "base"]);
    let link = |file: &zoba_file::File| {
        let links = file.libraries.iter();
        links
            .map(|link| format!("{} {}", link.name, link.file))
            .collect::<Vec<_>>()
    };
    assert_eq!(link(&made.file), ["ui kit/ui.zob"]);
    assert_eq!(link(&made.libraries[0].1), ["base ../base.zob"]);
    assert_eq!(
        made.libraries[0].1.assets.len(),
        1,
        "a picture stays with the library that has it"
    );
    assert!(made.file.assets.is_empty());
    assert_eq!(
        notes(&made),
        [
            "A file couldn't be brought in: it isn't there (gone.pen)",
            "Its component, `gone:button`, isn't in the file (on lost)",
        ]
    );
}

#[test]
fn a_use_of_a_librarys_component_says_only_what_it_changes() {
    let made = linked();
    let save = layer(&made.file, "save");
    assert_eq!(save["of"], "ui:buttonen");
    assert_eq!(
        save["override"],
        json!({"label": {"fill": "$ui:ink", "text": "Save"}})
            .to_string()
            .parse::<Json>()
            .map_or(json!(null), |wanted| {
                let mut named = serde_json::Map::new();
                for (key, value) in wanted.as_object().unwrap() {
                    named.insert(crate::ids::zoba_id(key).to_string(), value.clone());
                }
                Json::Object(named)
            })
    );
    assert_eq!(save.get("fill"), None);
    // Two files away, a variable has no name here, so its value is used.
    let world_file = &made.libraries[0].1;
    assert_eq!(layer(world_file, "button")["stroke"]["paint"], "$base:line");
}

#[test]
fn what_is_drawn_needs_no_library_to_be_checked() {
    let made = linked();
    assert_eq!(drawn(&made.file).len(), 3);
}
