//
//  Zoba
//  go_tests.rs
//
//  Created by Ngonidzashe Mangudya on 02/01/2027.
//  Copyright (c) 2027 Codecraft Solutions.
//

//! Checks that links are read as they were written.

use proptest::prelude::*;
use serde_json::{Value as Json, json};

use super::*;
use crate::{Key, Value, testing::value_for};

fn read(json: &Json) -> Result<Go, String> {
    Go::from_json(json).map_err(|error| error.to_string())
}

#[test]
fn the_shortest_form_is_written() {
    for (given, written) in [
        (json!("pay12345"), json!("pay12345")),
        (json!({"to": "pay12345"}), json!("pay12345")),
        (
            json!({"to": "pay12345", "as": "screen", "move": "none"}),
            json!("pay12345"),
        ),
        (json!({"to": "back", "as": "over"}), json!("back")),
        (
            json!({"to": "next", "move": "slide"}),
            json!({"to": "next", "move": "push"}),
        ),
        (
            json!({"move": "up", "as": "overlay", "to": "pay12345"}),
            json!({"to": "pay12345", "as": "over", "move": "up"}),
        ),
        (
            json!({"show": {"state": "on"}}),
            json!({"show": {"state": "on"}}),
        ),
    ] {
        assert_eq!(read(&given).unwrap().to_json(), written);
    }
}

#[test]
fn what_leads_nowhere_is_refused() {
    for odd in [
        json!("somewhere"),
        json!(4),
        json!({}),
        json!({"to": 4}),
        json!({"to": "pay12345", "as": "under"}),
        json!({"to": "pay12345", "move": "spin"}),
        json!({"to": "pay12345", "speed": 2}),
        json!({"show": {}}),
        json!({"show": {"state": 1}}),
        json!({"show": {"state": "on"}, "to": "pay12345"}),
    ] {
        assert!(read(&odd).is_err(), "{odd}");
    }
}

#[test]
fn only_links_to_screens_can_be_pointed_elsewhere() {
    let (one, other): (Id, Id) = ("pay12345".parse().unwrap(), "done1234".parse().unwrap());
    let over = read(&json!({"to": "pay12345", "as": "over"})).unwrap();
    assert_eq!(over.screen(), Some(one));
    assert_eq!(
        over.leading_to(other).to_json(),
        json!({"to": "done1234", "as": "over"})
    );
    assert_eq!(Go::Back.leading_to(other), Go::Back);
    assert_eq!(Go::Back.screen(), None);
}

proptest! {
    #![proptest_config(ProptestConfig { rng_seed: proptest::test_runner::RngSeed::Fixed(51), ..ProptestConfig::with_cases(256) })]

    #[test]
    fn a_link_is_the_same_once_written(json in value_for(Key::Go)) {
        let value = Key::Go.read(&json).unwrap();
        prop_assert_eq!(Key::Go.read(&value.to_json()).unwrap(), value.clone());
        let is_link = matches!(value, Value::Go(_));
        prop_assert!(is_link);
    }
}
