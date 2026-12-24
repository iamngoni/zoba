//
//  Zoba
//  vars_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for a design's variables and its libraries'.

use std::sync::Arc;

use serde_json::json;
use zoba_doc::{At, Draft, LibraryDocs, testing::path};

use super::*;
use crate::testing::themed;

/// A design that uses a library called `kit`.
fn with_kit() -> Document {
    let kit = themed(
        &json!({"mode": ["light", "dark"], "size": ["small"]}),
        &json!({"ink": {"light": "#111111", "dark": "#EEEEEE"}, "gap": 8, "edge": "$gap"}),
        &[
            json!({"id": "card0001", "type": "frame", "component": true, "layout": "row", "gap": "$gap"}),
        ],
    );
    let own = themed(
        &json!({"mode": ["light", "dark", "dim"]}),
        &json!({"ink": "#222222"}),
        &[],
    );
    let mut draft = Draft::new(&own);
    draft.add_library("kit", "kit.zob").unwrap();
    let linked: LibraryDocs = std::iter::once(("kit".into(), Arc::new(kit))).collect();
    draft.link(Arc::new(linked));
    let vars = json!({"text": "$kit:ink", "gone": {"type": "color", "value": "$ink"}});
    draft.set_vars(vars.as_object().unwrap()).unwrap();
    let layer = json!({"type": "rect", "w": 5, "h": 5, "radius": "$kit:gap", "fill": "$text"});
    draft
        .insert_json(&path("page0001"), At::End, &layer)
        .unwrap();
    draft.finish().0
}

#[test]
fn a_library_brings_its_variables() {
    let doc = with_kit();
    let tokens = Tokens::new(&doc);
    let names: Vec<&str> = tokens.all.iter().map(|token| &*token.name).collect();
    assert_eq!(
        names,
        ["ink", "text", "gone", "kit/ink", "kit/gap", "kit/edge"]
    );
    assert_eq!(tokens.own, 3);
    let kit = &doc.linked()["kit"];
    assert_eq!(tokens.at(&doc, "ink"), Some(0));
    assert_eq!(tokens.at(&doc, "kit:ink"), Some(3));
    assert_eq!(tokens.at(kit, "ink"), Some(3));
    assert_eq!(tokens.at(&doc, "kit:none"), None);
    assert_eq!(tokens.at(&doc, "other:ink"), None);
    // What the design does with it counts as well.
    let gap: Vec<Use> = tokens.all[4].uses.iter().copied().collect();
    assert_eq!(gap, [Use::Space, Use::Radius]);
}

#[test]
fn a_variable_is_followed_through_libraries_and_themes() {
    let doc = with_kit();
    let tokens = Tokens::new(&doc);
    let (light, dark) = (Theme::default(), one(&"mode".into(), &"dark".into()));
    let value = |at: usize, theme: &Theme| tokens.value(at, theme).unwrap().to_json();
    assert_eq!(value(1, &light), json!("#111111"));
    assert_eq!(value(1, &dark), json!("#EEEEEE"));
    assert_eq!(tokens.said(1, &light).1, Some(3));
    assert_eq!(tokens.said(0, &light).1, None);
    // It follows another, so it differs where that does.
    assert!(tokens.differs(1, &dark) && tokens.differs(3, &dark));
    assert!(!tokens.differs(0, &dark) && !tokens.differs(4, &dark));
}

#[test]
fn only_axes_that_change_something_matter() {
    let doc = with_kit();
    let tokens = Tokens::new(&doc);
    let words = |all: &[&str]| -> Vec<Name> { all.iter().map(|word| (*word).into()).collect() };
    let mode = words(&["light", "dark", "dim"]);
    assert_eq!(tokens.axes, [("mode".into(), mode.clone())]);
    assert_eq!(tokens.that_vary(&"mode".into(), &mode), [1, 3]);
}

#[test]
fn what_comes_to_nothing_is_left_out_and_said() {
    let doc = with_kit();
    let mut draft = Draft::new(&doc);
    // Nothing is behind the library any more.
    draft.link(Arc::default());
    let doc = draft.finish().0;
    for (kind, start) in [
        (Kind::Css, "/* Test's variables."),
        (Kind::Tailwind, "/* Test's variables."),
        (Kind::Dart, "// Test's variables."),
        (Kind::Swift, "// Test's variables."),
        (Kind::Rust, "//! Test's variables."),
    ] {
        let written = write(&doc, kind, "test tokens");
        assert!(written.text.starts_with(start), "{}", written.text);
        assert!(!written.text.contains("text"), "{}", written.text);
        assert_eq!(written.count, 2);
        assert_eq!(
            written.notes,
            ["Left out, because what they follow isn't there: text"]
        );
    }
}

#[test]
fn a_great_many_themes_are_cut_short() {
    let axis = json!(["a", "b", "c"]);
    let axes = json!({"one": axis, "two": axis, "three": axis});
    let ink = json!({"value": "#000000", "when": [
        {"one": "b", "value": "#111111"}, {"two": "b", "value": "#222222"}, {"three": "c", "value": "#333333"},
    ]});
    let doc = themed(&axes, &json!({"ink": ink}), &[]);
    let written = write(&doc, Kind::Rust, "tokens");
    assert_eq!(written.text.matches("pub const").count(), 16);
    assert_eq!(
        written.notes,
        ["Only the first 16 themes are there, because the axes have too many combinations"]
    );
    // A style sheet has room for all of them.
    assert_eq!(write(&doc, Kind::Css, "tokens").notes, [] as [String; 0]);
}
