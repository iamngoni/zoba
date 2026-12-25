//
//  Zoba
//  key_tests.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for keys.

use std::hash::{BuildHasher, RandomState};

use proptest::prelude::*;
use serde_json::json;

use super::*;
use crate::testing::{config, value_for};

#[test]
fn every_key_has_one_name() {
    let mut names = std::collections::HashSet::new();
    for key in Key::ALL {
        assert!(names.insert(key.name()), "{key} is listed twice");
        assert_eq!(key.name().parse::<Key>(), Ok(*key));
    }
    assert_eq!("colour".parse::<Key>(), Err(()));
}

#[test]
fn every_alias_leads_to_a_key() {
    for name in [
        "width",
        "height",
        "minWidth",
        "maxWidth",
        "minHeight",
        "maxHeight",
        "rotation",
        "position",
        "ref",
        "overrides",
        "content",
        "fontFamily",
        "fontSize",
        "fontWeight",
        "letterSpacing",
        "textAlignVertical",
        "strikethrough",
        "href",
        "maxLines",
        "textTransform",
        "fontFeatures",
        "geometry",
        "viewBox",
        "fillRule",
        "innerRadius",
        "polygonCount",
        "library",
        "flexDirection",
        "gridTemplateColumns",
        "spacing",
        "justifyContent",
        "alignItems",
        "flexWrap",
        "overflow",
        "background",
        "border",
        "cornerRadius",
        "effect",
        "blendMode",
        "context",
        "reusable",
    ] {
        let key = alias(name).unwrap_or_else(|| panic!("{name} has no alias"));
        assert!(
            key.parse::<Key>().is_ok(),
            "{name} leads to {key}, which isn't a key"
        );
    }
    assert_eq!(alias("wobble"), None);
}

#[test]
fn names_the_key_in_errors() {
    let says = |key: Key, json| key.read(&json).unwrap_err().to_string();
    assert_eq!(
        says(Key::Gap, json!("wide")),
        "`gap`: expected a number or \"$variable\", got \"wide\""
    );
    assert_eq!(
        says(Key::Weight, json!("chunky")),
        "`weight`: expected a weight from 100 to 900, or \"$variable\", got \"chunky\""
    );
    assert_eq!(
        says(Key::Features, json!(["tabular"])),
        "`features[0]`: expected a font feature of 4 letters, such as \"tnum\", or \"calt=0\" for \
         one that is off, got \"tabular\""
    );
    assert_eq!(
        says(Key::Box, json!([0, 0])),
        "`box`: expected x, y, width and height, such as [0,0,24,24], got [0,0]"
    );
    assert_eq!(
        says(Key::Place, json!("anywhere")),
        "`place`: expected one of free flow, got \"anywhere\""
    );
    assert_eq!(
        says(Key::Of, json!("Button")),
        "`of`: expected a component's ID, got \"Button\""
    );
    assert_eq!(
        says(Key::Replaces, json!("icon")),
        "`replaces`: expected a part's path, such as \"r3nt8901/ic0n4567\", got \"icon\""
    );
    assert_eq!(
        says(Key::Asset, json!("a b")),
        "`asset`: expected an asset's ID, got \"a b\""
    );
    assert!(says(Key::Axes, json!({"optical": 4})).contains("4 letter axis"));
}

#[test]
fn reads_weights_by_name() {
    for (name, weight) in [
        ("thin", 100),
        ("extra-light", 200),
        ("Light", 300),
        ("normal", 400),
        ("Regular", 400),
        ("medium", 500),
        ("Semi Bold", 600),
        ("bold", 700),
        ("extrabold", 800),
        ("black", 900),
        ("600", 600),
    ] {
        assert_eq!(
            Key::Weight.read(&json!(name)).unwrap().to_json(),
            json!(weight),
            "{name}"
        );
    }
    assert_eq!(
        Key::Weight.read(&json!("$weight")).unwrap().to_json(),
        json!("$weight")
    );
    assert_eq!(Key::Weight.read(&json!(450)).unwrap().to_json(), json!(450));
}

#[test]
fn a_use_can_undo_what_its_component_says() {
    let gap = Key::Gap.read(&json!(0)).unwrap();
    assert!(Key::Gap.is_default(&Kind::Frame, &gap));
    assert!(!Key::Gap.is_default(&Kind::Use, &gap));
    let x = Key::X.read(&json!(0)).unwrap();
    assert!(Key::X.is_default(&Kind::Use, &x));
}

#[test]
fn knows_which_keys_fit_which_layers() {
    assert!(Key::Padding.fits(&Kind::Frame) && !Key::Padding.fits(&Kind::Text));
    assert!(
        Key::Padding.fits(&Kind::Use) && Key::Set.fits(&Kind::Use) && !Key::Set.fits(&Kind::Frame)
    );
    assert!(Key::Fill.fits(&Kind::Icon) && !Key::Fill.fits(&Kind::Script));
    // A note has paper, but no border.
    assert!(Key::Fill.fits(&Kind::Note) && !Key::Stroke.fits(&Kind::Note));
    assert!(Key::Text.fits(&Kind::Note) && !Key::Runs.fits(&Kind::Note));
    assert!(
        Key::Fill.fits(&Kind::Other("sound".into()))
            && !Key::Component.fits(&Kind::Other("sound".into()))
    );
    for kind in Kind::ALL {
        assert!(
            Key::X.fits(kind) && Key::Hidden.fits(kind),
            "{}",
            kind.name()
        );
    }
}

#[test]
fn font_features_can_be_off_or_take_another_form() {
    let read = |json| Key::Features.read(&json).map(|own| own.to_json());
    let same = json!(["tnum", "ss01=2", "calt=0"]);
    assert_eq!(read(same.clone()), Ok(same));
    assert_eq!(
        read(json!(["liga=1", "-liga"])),
        Ok(json!(["liga", "liga=0"]))
    );
    for wrong in ["ss01=two", "ss01=300", "=1", "liga=", "--liga"] {
        assert!(read(json!([wrong])).is_err(), "{wrong}");
    }
}

#[test]
fn compares_what_it_only_keeps_by_content() {
    let hash = RandomState::new();
    let set = |json| Key::Set.read(&json).unwrap();
    assert_eq!(
        hash.hash_one(set(json!({"a": 1, "b": 2}))),
        hash.hash_one(set(json!({"b": 2, "a": 1})))
    );
    let pen = |json| Key::Pen.read(&json).unwrap();
    assert_eq!(
        hash.hash_one(pen(json!({"a": 1}))),
        hash.hash_one(pen(json!({"a": 1})))
    );
    assert_ne!(pen(json!({"a": 1})), pen(json!({"a": 2})));
}

proptest! {
    #![proptest_config(config(400))]

    #[test]
    fn every_value_reads_back_the_same((key, json) in proptest::sample::select(Key::ALL).prop_flat_map(|key| value_for(key).prop_map(move |json| (key, json)))) {
        let value = key.read(&json).unwrap();
        let written = value.to_json();
        let again = key.read(&written).unwrap();
        prop_assert_eq!(&again, &value, "{} as {}", key, written);
        prop_assert_eq!(again.to_json(), written);
    }
}
