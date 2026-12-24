//
//  Zoba
//  uses_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for what variables are used for.

use serde_json::{Value as Json, json};

use super::*;
use crate::testing::themed;

fn uses(vars: &Json, layers: &[Json]) -> Vec<(String, Vec<Use>)> {
    let uses = uses_of(&themed(&json!({}), vars, layers));
    let mut uses: Vec<_> = uses
        .into_iter()
        .map(|(name, own)| (name.to_string(), own.into_iter().collect()))
        .collect();
    uses.sort();
    uses
}

/// What one variable is for when a layer has these keys.
fn in_layer(keys: &Json) -> Vec<Use> {
    let mut layer = json!({"type": "frame", "layout": "row"});
    layer
        .as_object_mut()
        .unwrap()
        .extend(keys.as_object().unwrap().clone());
    uses(&json!({"v": 4}), &[layer]).remove(0).1
}

#[test]
fn the_layers_say_what_a_number_is_for() {
    for (keys, own) in [
        (json!({"gap": "$v"}), Use::Space),
        (json!({"padding": [0, 0, 0, "$v"]}), Use::Space),
        (json!({"w": "$v"}), Use::Size),
        (json!({"maxH": "$v"}), Use::Size),
        (
            json!({"layout": "grid", "columns": ["$v", "1fr"]}),
            Use::Size,
        ),
        (json!({"radius": [0, 0, "$v", 0]}), Use::Radius),
        (json!({"opacity": "$v"}), Use::Opacity),
        (json!({"rotate": "$v"}), Use::Turn),
        (
            json!({"stroke": {"paint": "#000", "width": "$v"}}),
            Use::Border,
        ),
        (
            json!({"fill": {"paint": "solid", "color": "#000", "opacity": "$v"}}),
            Use::Opacity,
        ),
        (
            json!({"fill": {"paint": "linear", "stops": [["#000", 0], ["#FFF", "$v"]]}}),
            Use::Count,
        ),
        (
            json!({"effects": [{"effect": "blur", "radius": "$v"}]}),
            Use::Blur,
        ),
        (
            json!({"effects": [{"effect": "backdrop-blur", "radius": "$v"}]}),
            Use::Blur,
        ),
        (
            json!({"effects": [{"effect": "glass", "refraction": "$v"}]}),
            Use::Count,
        ),
        (
            json!({"effects": [{"effect": "shadow", "y": "$v"}]}),
            Use::Shift,
        ),
    ] {
        assert_eq!(in_layer(&keys), [own], "{keys}");
    }
    let both = in_layer(
        &json!({"gap": "$v", "radius": "$v", "effects": [{"effect": "shadow", "blur": "$v"}]}),
    );
    assert_eq!(both, [Use::Space, Use::Radius, Use::Blur]);
}

#[test]
fn so_do_words_and_the_parts_of_a_use() {
    let vars = json!({
        "size": 14, "heavy": 700, "tight": 1.2, "wide": 0.4, "face": "Lora", "pic": "heart",
        "hello": "Hi", "run": 20, "part": 9,
    });
    let found = uses(
        &vars,
        &[
            json!({"type": "text", "text": {"var": "hello"}, "font": "$face", "size": "$size",
                   "weight": "$heavy", "lineHeight": "$tight", "tracking": "$wide"}),
            json!({"type": "text", "runs": [{"text": "a", "size": "$run"}, {"text": "b"}]}),
            json!({"type": "icon", "icon": "$pic"}),
            json!({"id": "card0001", "type": "frame", "component": true, "children": [
                {"id": "1nner001", "type": "rect", "w": 4, "h": 4}]}),
            json!({"type": "use", "of": "card0001", "override": {"1nner001": {"radius": "$part"}}}),
        ],
    );
    let found: Vec<(&str, &[Use])> = found
        .iter()
        .map(|(name, own)| (name.as_str(), &own[..]))
        .collect();
    assert_eq!(
        found,
        [
            ("face", &[Use::Font][..]),
            ("heavy", &[Use::Weight]),
            ("hello", &[Use::Words]),
            ("part", &[Use::Radius]),
            ("pic", &[Use::Words]),
            ("run", &[Use::Letters]),
            ("size", &[Use::Letters]),
            ("tight", &[Use::Leading]),
            ("wide", &[Use::Tracking]),
        ]
    );
}

#[test]
fn what_follows_a_variable_uses_it_the_same_way() {
    let vars = json!({"a": "$b", "b": "$c", "c": 8});
    let found = uses(
        &vars,
        &[json!({"type": "rect", "w": 5, "h": 5, "radius": "$a", "opacity": "$c"})],
    );
    assert_eq!(found[0].1, [Use::Radius]);
    assert_eq!(found[1].1, [Use::Radius]);
    assert_eq!(found[2].1, [Use::Radius, Use::Opacity]);
}

#[test]
fn a_name_says_it_when_nothing_uses_it() {
    let vars = json!({
        "radius-card": 8, "font-weight-bold": 700, "leading-tight": 1.1, "tracking-wide": 1,
        "opacity-off": 0.4, "stroke-thin": 1, "blur-deep": 40, "text-lg": 20, "aspect-ratio": 1.5,
        "gutter": 16, "font-body": "Inter", "greeting": "Hi", "ink": "#000000", "size/context": 240,
    });
    let found = uses(&vars, &[]);
    let of = |name: &str| {
        let found = found.iter().find(|(own, _)| own == name);
        found.unwrap().1[0]
    };
    for (name, own) in [
        ("radius-card", Use::Radius),
        ("font-weight-bold", Use::Weight),
        ("leading-tight", Use::Leading),
        ("tracking-wide", Use::Tracking),
        ("opacity-off", Use::Opacity),
        ("stroke-thin", Use::Border),
        ("blur-deep", Use::Blur),
        ("text-lg", Use::Letters),
        ("aspect-ratio", Use::Count),
        ("gutter", Use::Space),
        ("size/context", Use::Space),
        ("font-body", Use::Font),
        ("greeting", Use::Words),
    ] {
        assert_eq!(of(name), own, "{name}");
    }
}
