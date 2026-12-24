//
//  Zoba
//  args_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for reading what an agent gives a tool.

use proptest::prelude::*;
use serde_json::json;
use zoba_doc::testing::map;

use super::*;

fn args(json: &Json) -> Args {
    Args::new(map(json))
}

#[test]
fn values_have_more_than_one_name() {
    let mut given = args(&json!({"path": "home.zob", "file": null, "size": 12}));
    assert_eq!(given.take(&["path"]), Some(json!("home.zob")));
    // What isn't given and what is given as nothing are the same.
    assert_eq!(given.take(&["file"]), None);
    assert_eq!(given.text(&["fontSize", "size"]), Ok(Some("12".to_owned())));
    assert_eq!(given.left(), Vec::<&str>::new());
    let mut both = args(&json!({"to": 1, "path": 2}));
    assert_eq!(both.take(&["to", "path"]), Some(json!(1)));
    assert_eq!(both.left(), ["path"]);
}

#[test]
fn text_has_to_be_text() {
    let mut given = args(&json!({"name": ["a"], "empty": "  ", "code": "x"}));
    assert_eq!(
        given.text(&["name"]).unwrap_err(),
        "`name` takes text, not `[\"a\"]`"
    );
    assert_eq!(
        given.need(&["empty"], "what to write").unwrap_err(),
        "`empty` is missing: what to write"
    );
    assert!(given.need(&["gone"], "what to write").is_err());
    assert_eq!(given.need(&["code"], ""), Ok("x".to_owned()));
}

#[test]
fn numbers_and_switches_may_be_written_as_text() {
    let mut given = args(&json!({
        "a": "12.5", "b": 3, "c": "wide", "d": "inf", "e": "true", "f": "false", "g": false,
        "h": "yes", "i": -4, "j": 2.6,
    }));
    assert_eq!(given.number(&["a"]), Ok(Some(12.5)));
    assert_eq!(given.number(&["b"]), Ok(Some(3.0)));
    assert_eq!(
        given.number(&["c"]).unwrap_err(),
        "`c` takes a number, not `\"wide\"`"
    );
    assert!(given.number(&["d"]).is_err());
    assert_eq!(given.number(&["gone"]), Ok(None));
    assert_eq!(given.flag(&["e"]), Ok(Some(true)));
    assert_eq!(given.flag(&["f"]), Ok(Some(false)));
    assert_eq!(given.flag(&["g"]), Ok(Some(false)));
    assert_eq!(
        given.flag(&["h"]).unwrap_err(),
        "`h` takes true or false, not `\"yes\"`"
    );
    assert_eq!(given.flag(&["gone"]), Ok(None));
    assert_eq!(given.count(&["i"]), Ok(Some(0)));
    assert_eq!(given.count(&["j"]), Ok(Some(3)));
}

#[test]
fn lists_and_objects_may_be_written_as_text() {
    let mut given = args(&json!({
        "ids": "[\"rent0001\", {\"id\": \"card0001\"}]", "theme": " {\"mode\": \"dark\"}",
        "name": "[draft]", "text": "{", "list": [1],
    }));
    assert_eq!(
        given.list(&["ids"]),
        Ok(vec!["rent0001".to_owned(), "card0001".to_owned()])
    );
    assert_eq!(given.take_whole(&["theme"]), Some(json!({"mode": "dark"})));
    // Names can start like that too.
    assert_eq!(given.list(&["name"]), Ok(vec!["[draft]".to_owned()]));
    assert_eq!(given.take_whole(&["text"]), Some(json!("{")));
    assert_eq!(given.take_whole(&["list"]), Some(json!([1])));
    assert_eq!(given.take_whole(&["gone"]), None);
}

#[test]
fn one_layer_is_a_list_too() {
    let mut given = args(&json!({
        "one": "Bill", "read": {"id": "card0001", "name": "Card"}, "many": ["Bill", {"id": "x"}],
        "odd": [3], "empty": {"name": "Card"},
    }));
    assert_eq!(given.list(&["one"]), Ok(vec!["Bill".to_owned()]));
    assert_eq!(given.list(&["read"]), Ok(vec!["card0001".to_owned()]));
    assert_eq!(
        given.list(&["many"]),
        Ok(vec!["Bill".to_owned(), "x".to_owned()])
    );
    assert_eq!(given.list(&["gone"]), Ok(Vec::new()));
    assert_eq!(
        given.list(&["odd"]).unwrap_err(),
        "`odd` takes IDs, paths or names, not `3`"
    );
    assert!(given.list(&["empty"]).is_err());
}

#[test]
fn objects_may_be_written_as_text() {
    let mut given = args(&json!({"a": {"w": 1}, "b": "{\"w\": 1}", "c": "wide", "d": 1}));
    let there = Ok(Some(map(&json!({"w": 1}))));
    assert_eq!(given.map(&["a"]), there);
    assert_eq!(given.map(&["b"]), there);
    assert_eq!(
        given.map(&["c"]).unwrap_err(),
        "`c` takes an object, not `\"wide\"`"
    );
    assert_eq!(
        given.map(&["d"]).unwrap_err(),
        "`d` takes an object, not `1`"
    );
    assert_eq!(given.map(&["gone"]), Ok(None));
}

fn json() -> impl Strategy<Value = Json> {
    let leaf = prop_oneof![
        Just(Json::Null),
        any::<bool>().prop_map(Json::from),
        any::<f64>().prop_map(Json::from),
        ".*".prop_map(Json::from),
    ];
    leaf.prop_recursive(3, 16, 4, |inner| {
        prop_oneof![
            proptest::collection::vec(inner.clone(), 0..4).prop_map(Json::from),
            proptest::collection::btree_map("[a-e]", inner, 0..4)
                .prop_map(|map| Json::Object(map.into_iter().collect())),
        ]
    })
}

proptest! {
    #![proptest_config(ProptestConfig {
        rng_seed: proptest::test_runner::RngSeed::Fixed(20_261_224),
        ..ProptestConfig::default()
    })]

    /// Whatever is given, it is either understood or refused in words, and
    /// asked for once it is gone.
    #[test]
    fn anything_can_be_given(value in json()) {
        let read: [fn(&mut Args) -> Answer<bool>; 6] = [
            |args| args.text(&["key"]).map(|value| value.is_some()),
            |args| args.flag(&["key"]).map(|value| value.is_some()),
            |args| args.number(&["key"]).map(|value| value.is_some()),
            |args| args.count(&["key"]).map(|value| value.is_some()),
            |args| args.list(&["key"]).map(|value| !value.is_empty()),
            |args| args.map(&["key"]).map(|value| value.is_some()),
        ];
        for read in read {
            let mut args = args(&json!({"key": value, "other": 1}));
            match read(&mut args) {
                Ok(is_there) => prop_assert!(!(is_there && value.is_null())),
                Err(error) => prop_assert!(error.starts_with("`key` takes ")),
            }
            prop_assert_eq!(args.left(), ["other"]);
        }
    }

    /// A value that is shown short is the start of the whole.
    #[test]
    fn long_values_are_cut(text in ".{0,90}") {
        let value = json!(text);
        let shown = short(&value);
        let inside = shown.trim_matches('`');
        let whole = value.to_string();
        prop_assert!(shown.chars().count() <= 63);
        if whole.chars().count() > 60 {
            prop_assert!(whole.starts_with(inside.strip_suffix('…').unwrap()));
        } else {
            prop_assert_eq!(shown, format!("`{whole}`"));
        }
    }
}
