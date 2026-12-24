//
//  Zoba
//  sheet_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for the classes of a page and what they say.

use super::*;
use crate::page::element::{Inside, Place};

fn called(name: &str, width: &str) -> Element {
    let mut element = Element::new("div", name);
    element.style.put("width", width);
    element
}

#[test]
fn what_looks_the_same_shares_a_class() {
    let mut root = called("list", "9px");
    let mut bare = Element::new("div", "bare");
    bare.inside.push(Inside::Element(called("row", "1px")));
    let rows = [
        called("row", "1px"),
        called("row", "2px"),
        called("row-2", "2px"),
        called("row", "2px"),
        called("item", "1px"),
        bare,
    ];
    root.inside = rows.map(Inside::Element).into();
    let mut rules = Rules::default();
    rules.dress(&mut root);
    let mut classes = Vec::new();
    root.walk(&mut |element| classes.push(&*element.class));
    assert_eq!(
        classes,
        [
            "list", "row", "row-2", "row-2-2", "row-2", "item", "", "row"
        ]
    );
    assert_eq!(
        rules.write(),
        "\
.list {
  width: 9px;
}

.row {
  width: 1px;
}

.row-2 {
  width: 2px;
}

.row-2-2 {
  width: 2px;
}

.item {
  width: 1px;
}
"
    );
}

#[test]
fn sheets_get_rules_of_their_own() {
    let mut box_ = Element::new("div", "box");
    let sheet = |place: Place| Sheet {
        place,
        style: Style::default().with("content", "\"\""),
    };
    box_.sheets = vec![sheet(Place::Before), sheet(Place::After)];
    let mut glass = Element::new("div", "glass");
    glass.style.put("backdrop-filter", "blur(4px)");
    box_.inside.push(Inside::Element(glass));
    let mut rules = Rules::default();
    rules.dress(&mut box_);
    assert_eq!(
        rules.write(),
        "\
.box::before {
  content: \"\";
}

.box::after {
  content: \"\";
}

.glass {
  -webkit-backdrop-filter: blur(4px);
  backdrop-filter: blur(4px);
}
"
    );
}

#[test]
fn only_what_is_there_is_reset() {
    let start =
        "*,\n::before,\n::after {\n  box-sizing: border-box;\n  margin: 0;\n  padding: 0;\n}\n";
    assert_eq!(reset(&Element::new("div", "box")), start);
    let mut root = Element::new("main", "home");
    let tags = ["svg", "h2", "h1", "button", "a", "p", "img"];
    root.inside = tags
        .map(|tag| Inside::Element(Element::new(tag, tag)))
        .into();
    assert_eq!(
        reset(&root).strip_prefix(start).unwrap(),
        "
img,
svg {
  display: block;
}

h1,
h2 {
  font: inherit;
}

button {
  font: inherit;
  color: inherit;
  background: none;
  border: 0;
  cursor: pointer;
}

a {
  color: inherit;
  text-decoration: none;
}
"
    );
}
