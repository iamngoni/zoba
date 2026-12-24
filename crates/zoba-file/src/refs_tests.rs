//
//  Zoba
//  refs_tests.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use std::collections::BTreeSet;

use proptest::prelude::*;
use serde_json::{Value as Json, json};

use super::*;
use crate::{Key, testing};

/// Writes down everything it is shown.
#[derive(Default)]
struct Seen {
    vars: BTreeSet<String>,
    assets: BTreeSet<String>,
    components: BTreeSet<String>,
}

impl Refs for Seen {
    fn var(&mut self, name: &Name) -> Option<Name> {
        self.vars.insert(name.to_string());
        None
    }
    fn asset(&mut self, id: &AssetId) -> Option<AssetId> {
        self.assets.insert(id.to_string());
        None
    }
    fn component(&mut self, of: &Ref) -> Option<Ref> {
        self.components.insert(of.to_string());
        None
    }
}

/// Puts `from` at the front of every name, or takes it off again.
struct Prefix(bool);

impl Refs for Prefix {
    fn var(&mut self, name: &Name) -> Option<Name> {
        if self.0 {
            Some(format!("kit:{name}").into())
        } else {
            name.strip_prefix("kit:").map(Name::from)
        }
    }
}

fn seen(key: Key, value: &Json) -> Seen {
    let mut seen = Seen::default();
    let value = key.read(value).expect("a value that fits");
    assert_eq!(value.map_refs(&mut seen), None, "looking changes nothing");
    seen
}

fn words(all: &[&str]) -> BTreeSet<String> {
    all.iter().map(ToString::to_string).collect()
}

#[test]
fn finds_variables_wherever_they_can_be() {
    let cases = [
        (Key::X, json!("$a")),
        (Key::W, json!("$a")),
        (Key::Hidden, json!("$a")),
        (Key::Font, json!("$a")),
        (Key::Text, json!({"var": "a"})),
        (Key::Gap, json!([4, "$a"])),
        (Key::Padding, json!([1, 2, "$a", 4])),
        (Key::Radius, json!([1, 2, 3, "$a"])),
        (Key::Columns, json!(["1fr", "$a"])),
        (Key::Fill, json!("$a")),
        (
            Key::Fill,
            json!({"paint": "linear", "stops": [["#000", 0], ["$a", 1]]}),
        ),
        (
            Key::Fill,
            json!({"paint": "radial", "stops": [["#000", "$a"]]}),
        ),
        (
            Key::Fill,
            json!({"paint": "mesh", "colors": ["#000", "#000", "#000", "$a"]}),
        ),
        (
            Key::Fill,
            json!({"paint": "solid", "color": "#000", "opacity": "$a"}),
        ),
        (
            Key::Fill,
            json!({"paint": "solid", "color": "#000", "hidden": "$a"}),
        ),
        (
            Key::Fill,
            json!({"paint": "shader", "asset": "grain-71bc02", "inputs": {"size": "$a"}}),
        ),
        (Key::Stroke, json!({"paint": "$a"})),
        (
            Key::Stroke,
            json!({"paint": "#000", "width": [0, 0, "$a", 0]}),
        ),
        (Key::Effects, json!({"effect": "shadow", "blur": "$a"})),
        (Key::Effects, json!({"effect": "shadow", "color": "$a"})),
        (Key::Effects, json!({"effect": "blur", "radius": "$a"})),
        (Key::Effects, json!({"effect": "glass", "depth": "$a"})),
        (Key::Effects, json!({"effect": "glass", "tint": "$a"})),
        (
            Key::Effects,
            json!({"effect": "blur", "radius": 1, "hidden": "$a"}),
        ),
        (
            Key::Effects,
            json!({"effect": "shader", "asset": "x-1", "inputs": {"size": "$a"}}),
        ),
        (Key::Runs, json!([{"text": "$no", "fill": "$a"}])),
        (Key::Override, json!({"t1tle567": {"fill": "$a"}})),
        (Key::Set, json!({"tone": "$a"})),
        (Key::Set, json!({"label": {"var": "a"}})),
        (Key::Set, json!({"stroke": [{"paint": "$a"}]})),
        (Key::Inputs, json!({"size": "$a"})),
    ];
    for (key, value) in cases {
        assert_eq!(seen(key, &value).vars, words(&["a"]), "{key}: {value}");
    }
}

#[test]
fn leaves_words_that_only_look_like_variables() {
    assert_eq!(seen(Key::Text, &json!("$450.00")).vars, words(&[]));
    assert_eq!(seen(Key::Name, &json!("$accent")).vars, words(&[]));
    assert_eq!(
        seen(Key::Inputs, &json!({"label": {"text": "$5"}})).vars,
        words(&[])
    );
}

#[test]
fn finds_assets_and_components() {
    assert_eq!(
        seen(
            Key::Fill,
            &json!([{"paint": "image", "asset": "hero-1"}, "#000"])
        )
        .assets,
        words(&["hero-1"])
    );
    assert_eq!(
        seen(
            Key::Fill,
            &json!({"paint": "shader", "asset": "grain-1", "inputs": {"map": "noise-2"}})
        )
        .assets,
        words(&["grain-1", "noise-2"])
    );
    assert_eq!(
        seen(
            Key::Effects,
            &json!({"effect": "shader", "asset": "ripple-1"})
        )
        .assets,
        words(&["ripple-1"])
    );
    assert_eq!(
        seen(Key::Asset, &json!("rope-1")).assets,
        words(&["rope-1"])
    );
    assert_eq!(
        seen(
            Key::Override,
            &json!({"t1tle567": {"fill": {"paint": "image", "asset": "hero-1"}}})
        )
        .assets,
        words(&["hero-1"])
    );
    assert_eq!(
        seen(Key::Of, &json!("kit:b1llrow1")).components,
        words(&["kit:b1llrow1"])
    );
    assert_eq!(
        seen(Key::Override, &json!({"ic0n4567": {"of": "b1llrow1"}})).components,
        words(&["b1llrow1"])
    );
    assert_eq!(
        seen(Key::Set, &json!({"icon": "b1llrow1"})).components,
        words(&["b1llrow1"])
    );
}

#[test]
fn puts_new_references_in_place() {
    struct Swap;
    impl Refs for Swap {
        fn asset(&mut self, id: &AssetId) -> Option<AssetId> {
            (id.as_str() == "old-1").then(|| "new-2".parse().expect("an ID"))
        }
        fn component(&mut self, of: &Ref) -> Option<Ref> {
            Some(Ref {
                library: Some("kit".into()),
                id: of.id,
            })
        }
    }
    let cases = [
        (
            Key::Fill,
            json!([{"paint": "image", "asset": "old-1"}, {"paint": "shader", "asset": "old-1", "inputs": {"map": "old-1"}}]),
            json!([{"paint": "image", "asset": "new-2"}, {"paint": "shader", "asset": "new-2", "inputs": {"map": "new-2"}}]),
        ),
        (
            Key::Effects,
            json!([{"effect": "shader", "asset": "old-1", "inputs": {"map": "old-1", "size": 3}}]),
            json!([{"effect": "shader", "asset": "new-2", "inputs": {"map": "new-2", "size": 3}}]),
        ),
        (Key::Of, json!("b1llrow1"), json!("kit:b1llrow1")),
        (
            Key::Set,
            json!({"icon": "b1llrow1", "picture": "old-1", "n": 4}),
            json!({"icon": "kit:b1llrow1", "n": 4, "picture": "new-2"}),
        ),
    ];
    for (key, before, after) in cases {
        let changed = key
            .read(&before)
            .expect("a value")
            .map_refs(&mut Swap)
            .expect("a change");
        assert_eq!(changed, key.read(&after).expect("a value"), "{key}");
    }
}

#[test]
fn a_layer_with_nothing_to_change_stays_as_it_is() {
    let layer = Layer::new(
        crate::Id::from_hash("a"),
        crate::Id::from_hash("b"),
        crate::Kind::Rect,
    )
    .with(Key::X, Value::Number(crate::Real::from(4).into()));
    assert_eq!(layer.map_refs(&mut Prefix(true)), None);
}

/// Calls dark night.
struct Night;

impl Refs for Night {
    fn theme(&mut self, theme: &Theme) -> Option<Theme> {
        let dark = theme.0.get("mode").filter(|own| &***own == "dark")?;
        let mut new = theme.clone();
        new.0
            .insert("mode".into(), dark.replace("dark", "night").into());
        Some(new)
    }
}

#[test]
fn themes_are_seen_wherever_they_are() {
    let layer = |mode: &str| {
        let keys = json!({
            "layer": "use00001", "in": "page0001", "type": "use", "of": "card0001",
            "theme": {"mode": mode, "size": "big"}, "override": {"part0001": {"theme": {"mode": mode}}},
            "variant": {"mode": "dark"},
        });
        let keys = keys.as_object().expect("an object");
        Layer::from_json(keys, |odd| panic!("{odd}")).expect("a layer")
    };
    // The variants of a component have nothing to do with it.
    assert_eq!(layer("dark").map_refs(&mut Night), Some(layer("night")));
    assert_eq!(layer("light").map_refs(&mut Night), None);
}

#[test]
fn follows_variables_that_follow_others() {
    for kind in ["color", "number", "toggle"] {
        let value = VarValue::read(kind, &json!("$a")).expect("a value");
        assert_eq!(
            value.map_refs(&mut Prefix(true)),
            Some(VarValue::read(kind, &json!("$kit:a")).expect("a value"))
        );
    }
    let words = VarValue::read("text", &json!({"var": "a"})).expect("a value");
    assert_eq!(
        words.map_refs(&mut Prefix(true)),
        Some(VarValue::read("text", &json!({"var": "kit:a"})).expect("a value"))
    );
    assert_eq!(
        VarValue::read("text", &json!("$a"))
            .expect("a value")
            .map_refs(&mut Prefix(true)),
        None
    );
}

proptest! {
    #![proptest_config(testing::config(256))]

    #[test]
    fn renaming_and_back_changes_nothing(layer in testing::layer()) {
        if let Some(there) = layer.map_refs(&mut Prefix(true)) {
            prop_assert_ne!(&there, &layer);
            let back = there.map_refs(&mut Prefix(false)).expect("the same names to change back");
            prop_assert_eq!(back, layer);
        } else {
            let mut seen = Seen::default();
            layer.map_refs(&mut seen);
            prop_assert!(seen.vars.is_empty());
        }
    }
}
