//
//  Zoba
//  layer_tests.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for layers and pages.

use proptest::prelude::*;
use serde_json::json;

use super::*;
use crate::testing::{config, layer};

fn read(json: &Json) -> (Layer, Vec<String>) {
    let mut odd = Vec::new();
    let layer = Layer::from_json(json.as_object().unwrap(), |error| {
        odd.push(error.to_string());
    })
    .unwrap();
    (layer, odd)
}

#[test]
fn keeps_what_it_does_not_know() {
    let json = json!({"layer": "t1tle567", "in": "h0me1234", "type": "text", "text": "Hi", "size": "huge", "zebra": 1, "aura": {"b": 1, "a": 2}});
    let (layer, odd) = read(&json);
    assert_eq!(
        odd,
        ["`size`: expected a number or \"$variable\", got \"huge\""]
    );
    // Unknown keys come after known ones, in a settled order.
    assert_eq!(
        serde_json::to_string(&layer.to_json()).unwrap(),
        r#"{"layer":"t1tle567","in":"h0me1234","type":"text","text":"Hi","aura":{"b":1,"a":2},"size":"huge","zebra":1}"#
    );
    // Setting the key properly takes the place of the value that didn't fit.
    let mended = layer.with(Key::FontSize, Key::FontSize.read(&json!(32)).unwrap());
    assert_eq!(mended.to_json()["size"], json!(32));
}

#[test]
fn a_later_key_in_a_use_leaves_the_others_alone() {
    let json = json!({"layer": "r3nt8901", "in": "h0me1234", "type": "use", "of": "b1llrow2", "override": {
        "ic0n4567": {"fill": "#C8452F", "later": "pay12345", "opacity": "much"},
        "am0unt12": {"later": {"to": "back"}},
        "t1tle567": {"text": "Rent"},
        "title": {"text": "Gas"},
        "l1ne5678": 4,
    }});
    let (layer, odd) = read(&json);
    let Some(Value::Overrides(known)) = layer.get(Key::Override) else {
        panic!("it has none");
    };
    let known: Vec<String> = known.0.keys().map(ToString::to_string).collect();
    assert_eq!(known, ["ic0n4567", "t1tle567"]);
    // A key from later is nothing wrong, and what doesn't fit is.
    assert_eq!(odd.len(), 3, "{odd:?}");
    let says = |words: &[&str]| {
        odd.iter()
            .any(|own| words.iter().all(|word| own.contains(word)))
    };
    assert!(says(&["override", "ic0n4567", "opacity"]), "{odd:?}");
    assert!(
        says(&["override", "title", "a part's ID or path"]),
        "{odd:?}"
    );
    assert!(
        says(&["override", "l1ne5678", "an object of keys"]),
        "{odd:?}"
    );
    // All of it is written back, the same way every time.
    let line = layer.to_json();
    assert_eq!(line["override"], json["override"]);
    let parts: Vec<&String> = line["override"].as_object().unwrap().keys().collect();
    assert_eq!(
        parts,
        ["am0unt12", "ic0n4567", "l1ne5678", "t1tle567", "title"]
    );
    assert_eq!(read(&Json::Object(line)).0, layer);
}

#[test]
fn what_older_versions_do_not_know_stays_out_of_their_way() {
    // They show a use without any of its changes for one key they don't know.
    let json = json!({"layer": "r3nt8901", "in": "h0me1234", "type": "use", "of": "b1llrow2", "override": {
        "ic0n4567": {"fill": "#C8452F", "go": "pay12345", "stay": true},
        "am0unt12": {"go": "back"},
    }});
    let (layer, odd) = read(&json);
    assert!(odd.is_empty(), "{odd:?}");
    let line = layer.to_json();
    assert_eq!(line["override"], json!({"ic0n4567": {"fill": "#C8452F"}}));
    assert_eq!(
        line["parts"],
        json!({"am0unt12": {"go": "back"}, "ic0n4567": {"go": "pay12345", "stay": true}})
    );
    assert_eq!(read(&Json::Object(line.clone())).0, layer);

    // With nothing else to change, there is no `override` at all.
    let only = json!({"layer": "r3nt8901", "in": "h0me1234", "type": "use", "parts": {"am0unt12": {"go": "back", "later": 1}}});
    let (layer, _) = read(&only);
    assert_eq!(Json::Object(layer.to_json()), only);
}

#[test]
fn what_is_set_in_a_use_wins_over_what_did_not_fit() {
    let json = json!({"layer": "r3nt8901", "in": "h0me1234", "type": "use", "override": {
        "ic0n4567": {"opacity": "much", "zebra": 1},
    }});
    let (layer, _) = read(&json);
    let mended = Key::Override.read(&json!({"ic0n4567": {"opacity": 0.5}}));
    let mended = layer.with(Key::Override, mended.unwrap());
    assert_eq!(
        mended.to_json()["override"],
        json!({"ic0n4567": {"opacity": 0.5, "zebra": 1}})
    );
    // What isn't an object at all is kept as it is.
    let json = json!({"layer": "r3nt8901", "in": "h0me1234", "type": "use", "override": 4});
    let (layer, odd) = read(&json);
    assert_eq!((odd.len(), layer.get(Key::Override)), (1, None));
    assert_eq!(Json::Object(layer.to_json()), json);
}

#[test]
fn needs_an_id_a_parent_and_a_type() {
    for (json, says) in [
        (
            json!({"layer": 5, "in": "h0me1234", "type": "rect"}),
            "`layer`: expected text",
        ),
        (
            json!({"layer": "no", "in": "h0me1234", "type": "rect"}),
            "`layer`: expected an ID",
        ),
        (
            json!({"layer": "t1tle567", "type": "rect"}),
            "`in`: expected text, got nothing",
        ),
        (
            json!({"layer": "t1tle567", "in": "x", "type": "rect"}),
            "`in`: expected a page's or layer's ID",
        ),
        (json!({"layer": "t1tle567", "in": "h0me1234"}), "`type`"),
    ] {
        let error = Layer::from_json(json.as_object().unwrap(), |_| ())
            .unwrap_err()
            .to_string();
        assert!(error.contains(says), "{json} said: {error}");
    }
}

#[test]
fn answers_simple_questions() {
    let (layer, _) = read(
        &json!({"layer": "h0me1234", "in": "p1scrn00", "type": "frame", "component": true, "layout": "row", "w": 402, "h": "$tall", "gap": 0, "theme": {"mode": "dark"}}),
    );
    assert_eq!(layer.name(), "frame");
    assert_eq!(layer.with_name("Home").name(), "Home");
    assert!(layer.is_component() && !layer.is_on(Key::Hidden));
    assert_eq!(layer.layout(), LayoutMode::Row);
    assert_eq!(
        (
            layer.number(Key::W),
            layer.number(Key::H),
            layer.number(Key::X)
        ),
        (Some(402.0), None, None)
    );
    assert_eq!(layer.theme().unwrap().0.len(), 1);
    assert_eq!(layer.get(Key::Gap), None, "a gap of 0 goes without saying");
    assert_eq!(
        Layer::new(layer.id, layer.id, Kind::Rect).layout(),
        LayoutMode::Free
    );
    assert_eq!(Layer::new(layer.id, layer.id, Kind::Rect).theme(), None);
}

impl Layer {
    fn with_name(&self, name: &str) -> Self {
        self.clone().with(Key::Name, Value::Words(name.into()))
    }
}

#[test]
fn moves_and_clears() {
    let (mut layer, _) =
        read(&json!({"layer": "h0me1234", "in": "p1scrn00", "type": "rect", "fill": "#FFFFFF"}));
    layer.place(10.0, 0.0);
    assert_eq!(
        (layer.number(Key::X), layer.get(Key::Y)),
        (Some(10.0), None)
    );
    assert!(layer.remove(Key::Fill).is_some() && layer.remove(Key::Fill).is_none());
    assert_eq!(layer.props().len(), 1);
    let mut props = Props::default();
    assert!(props.is_empty());
    props.extend(layer.props());
    assert_eq!(
        props,
        layer
            .props()
            .iter()
            .map(|(key, value)| (key, value.clone()))
            .collect()
    );
}

#[test]
fn keeps_kinds_it_does_not_know() {
    let (layer, _) = read(
        &json!({"layer": "h0me1234", "in": "p1scrn00", "type": "hologram", "fill": "#FFFFFF"}),
    );
    assert_eq!(layer.kind, Kind::Other("hologram".into()));
    assert_eq!(layer.to_json()["type"], json!("hologram"));
    assert!(!layer.kind.holds_layers() && Kind::Group.holds_layers());
    for kind in Kind::ALL {
        assert_eq!(Kind::from_name(kind.name()), *kind);
    }
}

#[test]
fn reads_pages() {
    let json = json!({"page": "p1scrn00", "name": "Screens", "background": "#EAE9E4", "guide": 1});
    let page = Page::from_json(json.as_object().unwrap()).unwrap();
    assert_eq!(Json::Object(page.to_json()), json);
    assert!(Page::from_json(json!({"page": "p1"}).as_object().unwrap()).is_err());
    let error = Page::from_json(
        json!({"page": "p1scrn00", "background": 4})
            .as_object()
            .unwrap(),
    )
    .unwrap_err();
    assert!(error.to_string().starts_with("`background`"));
}

proptest! {
    #![proptest_config(config(400))]

    #[test]
    fn any_layer_reads_back_the_same(layer in layer()) {
        let line = serde_json::to_string(&layer.to_json()).unwrap();
        let (again, odd) = read(&serde_json::from_str(&line).unwrap());
        prop_assert!(odd.is_empty(), "{:?}", odd);
        prop_assert_eq!(&again, &layer);
        prop_assert_eq!(serde_json::to_string(&again.to_json()).unwrap(), line);
    }

    /// Whatever a later version adds to the parts of a use, this one reads the
    /// rest as if it weren't there, and writes all of it back.
    #[test]
    fn later_keys_change_nothing_about_a_use(
        parts in prop::collection::btree_map(
            "[a-z][a-z0-9]{7}",
            (prop::option::of(0..100_i32), prop::option::of(0..100_i32)),
            0..6,
        ),
    ) {
        let written = |with_later: bool| {
            let parts = parts.iter().filter_map(|(part, (known, later))| {
                let mut keys = JsonMap::new();
                keys.extend(known.map(|own| ("x".to_owned(), json!(own))));
                keys.extend(later.filter(|_| with_later).map(|own| ("later".to_owned(), json!(own))));
                (!keys.is_empty()).then(|| (part.clone(), Json::Object(keys)))
            });
            let parts: JsonMap = parts.collect();
            json!({"layer": "r3nt8901", "in": "h0me1234", "type": "use", "override": parts})
        };
        let ((plain, _), (layer, odd)) = (read(&written(false)), read(&written(true)));
        prop_assert!(odd.is_empty(), "{:?}", odd);
        prop_assert_eq!(layer.props(), plain.props());
        let line = layer.to_json();
        let own = line.get("override").cloned().unwrap_or_else(|| json!({}));
        prop_assert_eq!(&own, &written(true)["override"]);
        prop_assert_eq!(read(&Json::Object(line)).0, layer);
    }
}
