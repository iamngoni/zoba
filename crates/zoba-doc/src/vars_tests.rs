//
//  Zoba
//  vars_tests.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use serde_json::json;

use super::*;
use crate::{
    Draft,
    testing::{blank, map},
};

fn doc() -> Document {
    let mut draft = Draft::new(&blank());
    draft
        .set_axes(&map(
            &json!({"mode": ["light", "dark"], "size": ["md", "lg"]}),
        ))
        .expect("axes");
    draft
        .set_vars(&map(&json!({
            "ink": {"light": "#111111", "dark": "#EEEEEE"},
            "text": "$ink",
            "gap": {"value": 8, "when": [{"size": "lg", "value": 12}, {"size": "lg", "mode": "dark", "value": 16}]},
            "on": true,
            "font": "Inter",
        })))
        .expect("variables");
    // A draft never makes one that follows itself, but a file can say that.
    let ring = json!({"var": "loop", "type": "color", "value": "$loop"});
    with(&draft.finish().0, &ring)
}

/// A design as if its file said this about a variable.
fn with(doc: &Document, line: &serde_json::Value) -> Document {
    let new = Var::from_json(&map(line)).expect("a variable");
    let mut file = doc.to_file(|_| true);
    file.vars.retain(|var| var.name != new.name);
    file.vars.push(new);
    Document::from_file(file)
}

fn theme(pairs: &[(&str, &str)]) -> Theme {
    Theme(
        pairs
            .iter()
            .map(|(axis, value)| ((*axis).into(), (*value).into()))
            .collect(),
    )
}

#[test]
fn follows_themes_and_other_variables() {
    let doc = doc();
    let table = VarTable::new(&doc);
    let plain = table.theme(&Theme::default());
    let dark = table.theme(&theme(&[("mode", "dark")]));
    let color = |name: &str, theme: &Theme| {
        table
            .color(&Bind::Var(name.into()), theme)
            .map(|color| color.to_string())
    };
    assert_eq!(color("text", &plain).as_deref(), Some("#111111"));
    assert_eq!(color("text", &dark).as_deref(), Some("#EEEEEE"));
    let number = |theme: &Theme| table.number(&Bind::Var("gap".into()), theme);
    assert_eq!(number(&plain), Some(8.0));
    assert_eq!(number(&table.theme(&theme(&[("size", "lg")]))), Some(12.0));
    assert_eq!(
        number(&table.theme(&theme(&[("size", "lg"), ("mode", "dark")]))),
        Some(16.0),
        "the closest fit wins"
    );
}

#[test]
fn gives_nothing_for_the_wrong_type() {
    let doc = doc();
    let table = VarTable::new(&doc);
    let plain = table.theme(&Theme::default());
    assert_eq!(table.color(&Bind::Var("gap".into()), &plain), None);
    assert_eq!(table.number(&Bind::Var("ink".into()), &plain), None);
    assert_eq!(table.toggle(&Bind::Var("ink".into()), &plain), None);
    assert_eq!(table.words("ink", &plain), None);
    assert_eq!(
        table.words("gap", &plain).as_deref(),
        Some("8"),
        "a number can be shown as text"
    );
    assert_eq!(table.words("font", &plain).as_deref(), Some("Inter"));
    assert_eq!(table.toggle(&Bind::Var("on".into()), &plain), Some(true));
    assert_eq!(table.toggle(&Bind::Is(false), &plain), Some(false));
    assert_eq!(table.number(&Bind::Is(Real::ZERO), &plain), Some(0.0));
    assert_eq!(
        table.color(&Bind::Is(Color::BLACK), &plain),
        Some(Color::BLACK)
    );
    assert_eq!(table.value("loop", &plain), None, "it follows itself");
    assert_eq!(table.value("nope", &plain), None);
    assert_eq!(table.value("kit:ink", &plain), None);
}

#[test]
fn reads_a_librarys_variables() {
    let mut mine = blank();
    mine.link(std::sync::Arc::new(
        [("kit".into(), std::sync::Arc::new(doc()))].into(),
    ));
    let table = VarTable::new(&mine);
    let dark = table.theme(&theme(&[("mode", "dark")]));
    assert_eq!(
        table
            .color(&Bind::Var("kit:text".into()), &dark)
            .map(|color| color.to_string())
            .as_deref(),
        Some("#EEEEEE")
    );
    assert_eq!(table.value("kit:nope", &dark), None);
}

#[test]
fn sees_when_one_follows_itself() {
    let ink = json!({"var": "ink", "type": "color", "value": "#111111",
        "when": [{"mode": "dark", "value": "$text"}]});
    let doc = with(&doc(), &ink);
    let table = VarTable::new(&doc);
    let light = table.theme(&Theme::default());
    let dark = table.theme(&theme(&[("mode", "dark")]));
    assert!(!table.is_ring("text", &light));
    assert!(table.is_ring("text", &dark));
    assert!(table.is_ring("ink", &dark));
    assert!(table.is_ring("loop", &light));
    assert!(!table.is_ring("nope", &dark));
    assert_eq!(table.value("text", &dark), None);
}
