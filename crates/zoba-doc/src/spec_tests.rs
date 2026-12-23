//
//  Zoba
//  spec_tests.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use serde_json::json;

use super::*;

fn read(json: &Json) -> (Spec, Vec<String>) {
    let mut notes = Vec::new();
    let spec = Spec::read(json, LayoutMode::Free, &mut notes)
        .unwrap_or_else(|error| panic!("{json}: {error}"));
    (spec, notes)
}

#[test]
fn reads_a_layer_and_what_is_in_it() {
    let (spec, notes) = read(&json!({
        "type": "frame", "name": "Card", "id": "card0001", "layout": "column", "children": [
            {"text": "Title", "size": 20},
            {"type": "row", "gap": 4, "children": ["Plain words", {"icon": "check"}]},
            {"w": 40, "flex": 1}
        ]
    }));
    assert_eq!(notes, [] as [&str; 0]);
    assert_eq!(
        (spec.kind.clone(), spec.id, spec.count(), spec.depth()),
        (Kind::Frame, "card0001".parse().ok(), 6, 3)
    );
    let kinds: Vec<&str> = spec
        .children
        .iter()
        .map(|child| child.kind.name())
        .collect();
    assert_eq!(kinds, ["text", "frame", "rect"]);
    assert_eq!(
        spec.children[1].props.to_json(),
        *json!({"layout": "row", "gap": 4})
            .as_object()
            .expect("an object")
    );
    assert_eq!(
        spec.children[1].children[0].props.to_json(),
        *json!({"text": "Plain words"})
            .as_object()
            .expect("an object")
    );
    assert_eq!(
        spec.children[2].props.to_json(),
        *json!({"w": 40, "h": "fill"})
            .as_object()
            .expect("an object"),
        "flex fills the way its parent runs"
    );
}

#[test]
fn a_component_is_a_frame() {
    let (spec, _) = read(&json!({"type": "component", "name": "Chip"}));
    assert_eq!(spec.kind, Kind::Frame);
    assert_eq!(
        spec.props.to_json(),
        *json!({"name": "Chip", "component": true})
            .as_object()
            .expect("an object")
    );
}

#[test]
fn says_which_layer_it_is_talking_about() {
    let error = |json: Json| {
        Spec::read(&json, LayoutMode::Free, &mut Vec::new())
            .expect_err("it can't be read")
            .to_string()
    };
    assert_eq!(
        error(json!(4)),
        "expected a layer such as {\"type\":\"frame\",\"name\":\"Card\"}, got 4"
    );
    assert_eq!(
        error(
            json!({"type": "frame", "children": [{"type": "text", "name": "Title", "size": "big"}]})
        ),
        "text \"Title\": `size`: expected a number or \"$variable\", got \"big\""
    );
    assert_eq!(
        error(
            json!({"type": "text", "text": "A sentence that goes on for quite a while", "children": []})
        ),
        "text \"A sentence that goes on for q…\": a text can't hold layers. Make it a frame, with the text inside"
    );
    assert!(error(json!({"type": "button"})).starts_with("rect: `type`: expected one of frame"));
    let (_, notes) = read(
        &json!({"type": "frame", "children": [{"type": "icon", "icon": "check", "gap": 4}, {"type": "text", "color": null}]}),
    );
    assert_eq!(
        notes,
        [
            "icon \"check\": `gap` does nothing on an icon, so it was left out. Use a frame to arrange layers"
        ]
    );
}

#[test]
fn can_be_put_together_in_code() {
    let spec = Spec::new(Kind::Frame)
        .with(Key::Name, Value::Words("Card".into()))
        .containing([Spec::new(Kind::Text)]);
    assert_eq!(spec.count(), 2);
    assert_eq!(
        spec,
        read(&json!({"type": "frame", "name": "Card", "children": [{"type": "text"}]})).0
    );
}
