//
//  Zoba
//  read_tests.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for reading Pen's files.

#![allow(
    clippy::unwrap_used,
    clippy::needless_pass_by_value,
    reason = "tests may be blunt"
)]

use serde_json::json;

use super::*;

fn read(json: Json) -> Pen {
    Pen::read(json.to_string().as_bytes()).unwrap()
}

#[test]
fn anything_else_is_not_a_design() {
    for bytes in ["", "hello", "[]", "{}", "{\"children\": 3}"] {
        assert_eq!(Pen::read(bytes.as_bytes()).err(), Some(CantImport::NotPen));
    }
    let error = CantImport::NotPen.to_string();
    assert_eq!(error, "it isn't a design made with Pen");
}

#[test]
fn a_file_has_pages_or_is_one() {
    let old =
        read(json!({"children": [{"type": "frame", "id": "a"}, {"type": "text", "id": "b"}]}));
    assert_eq!(old.pages.len(), 1);
    assert_eq!(
        (&*old.pages[0].name, old.pages[0].children.len()),
        ("Page 1", 2)
    );

    let new = read(json!({"children": [
        {"type": "page", "id": "p1", "name": "Screens", "children": [{"type": "frame", "id": "a"}]},
        {"type": "page", "children": [{"type": "frame", "id": "b"}, 7, {"id": "no type"}]},
    ]}));
    let pages: Vec<_> = new
        .pages
        .iter()
        .map(|page| (&*page.id, &*page.name, page.children.len()))
        .collect();
    assert_eq!(pages, [("p1", "Screens", 1), ("page:2", "Page 2", 1)]);

    let empty = read(json!({"children": []}));
    assert_eq!(empty.pages.len(), 1, "a design always has a page");
}

#[test]
fn a_node_knows_its_family_and_its_id() {
    let pen = read(
        json!({"children": [{"type": "frame", "id": "card", "gap": 4, "children": [
            {"type": "text", "id": "title", "content": "Rent"},
            {"type": "icon_font", "iconFontName": "house"},
        ]}]}),
    );
    let card = pen.find("card").unwrap();
    let [title, icon] = pen.get(card).children[..] else {
        panic!("two children");
    };
    assert_eq!(pen.get(title).parent, Some(card));
    assert_eq!(pen.find("title"), Some(title));
    assert_eq!(
        (&*pen.get(icon).kind, &*pen.get(icon).id),
        ("icon", "node:2")
    );
    assert_eq!(pen.get(icon).keys["icon"], "house");
    assert_eq!(pen.get(card).keys.len(), 1, "only what it says of itself");
}

#[test]
fn a_use_says_what_it_changes() {
    let pen = read(
        json!({"children": [{"type": "ref", "id": "use", "ref": "card", "descendants": {
            "title": {"iconFontName": "house"},
            "list/row": {"children": [{"type": "text", "id": "new"}]},
            "mark": {"type": "ellipse", "id": "dot"},
            "odd": 3,
            "nothing": {"type": 4},
        }}]}),
    );
    let user = pen.find("use").unwrap();
    let changes = &pen.get(user).changes;
    assert_eq!(changes.len(), 3);
    assert_eq!(
        changes[0].keys["icon"], "house",
        "old names are brought up to date"
    );
    assert_eq!(changes[1].path, ["list", "row"]);
    let new = pen.find("new").unwrap();
    assert_eq!(changes[1].children, Some(vec![new]));
    let dot = pen.find("dot").unwrap();
    assert_eq!(changes[2].instead, Some(dot));
    assert_eq!(
        (pen.get(new).parent, pen.get(dot).parent),
        (Some(user), Some(user))
    );
}

#[test]
fn only_libraries_that_are_used_are_wanted() {
    let imports =
        json!({"ui": "ui.pen", "kit": "../kit.pen", "old": "old.pen", "ink": "ink.pen", "odd": 4});
    let pen = read(json!({
        "imports": imports,
        "variables": {"line": {"type": "color", "value": [{"value": "$ink:line"}]}},
        "children": [
            {"type": "ref", "id": "a", "ref": "ui:button"},
            {"type": "ref", "id": "b", "ref": "a", "descendants": {"t": {"fill": {"type": "color", "color": "$kit:accent"}}}},
            {"type": "text", "id": "c", "content": "old:fashioned"},
        ],
    }));
    let wanted: Vec<_> = pen.libraries().into_iter().map(|(name, _)| name).collect();
    assert_eq!(wanted, ["ui", "kit", "ink"]);
}

#[test]
fn files_are_found_from_another_folder() {
    let mut pen = read(json!({"children": [
        {"type": "rectangle", "id": "a", "url": "a.png",
            "fill": [{"type": "image", "url": "b.png"}, "url"], "stroke": {"url": "c.png"}},
        {"type": "ref", "id": "b", "ref": "a", "descendants": {"x": {"scriptUri": "d.js", "content": "e.js"}}},
    ]}));
    pen.moved(|path| format!("kit/{path}"));
    let node = pen.get(pen.find("a").unwrap());
    assert_eq!(node.keys["url"], "kit/a.png");
    assert_eq!(node.keys["fill"][0]["url"], "kit/b.png");
    assert_eq!(node.keys["stroke"]["url"], "kit/c.png");
    let change = &pen.get(pen.find("b").unwrap()).changes[0];
    assert_eq!(change.keys["scriptUri"], "kit/d.js");
    assert_eq!(change.keys["content"], "e.js");
}

#[test]
fn nothing_can_be_nested_without_end() {
    let mut text = "{\"children\":[".to_owned();
    let deep = 60;
    text.push_str(&"{\"type\":\"frame\",\"children\":[".repeat(deep));
    text.push_str(&"]}".repeat(deep));
    text.push_str("]}");
    assert_eq!(Pen::read(text.as_bytes()).unwrap().nodes.len(), deep);

    let mut pen = Pen::default();
    let node = json!({"type": "frame", "id": "too deep"});
    assert_eq!(pen.node(node, None, DEEPEST + 1), None);
}
