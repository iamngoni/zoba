//
//  Zoba
//  ids_tests.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for IDs.

#![allow(clippy::unwrap_used, reason = "tests may be blunt")]

use std::collections::HashSet;

use proptest::prelude::*;
use serde_json::json;

use super::*;

fn ids(names: &[&str]) -> Vec<Id> {
    let nodes: Vec<_> = names
        .iter()
        .map(|name| json!({"type": "rectangle", "id": name}))
        .collect();
    let pen = Pen::read(json!({"children": nodes}).to_string().as_bytes()).unwrap();
    let ids = Ids::new(&pen);
    (0..names.len()).map(|at| ids.node(at)).collect()
}

#[test]
fn a_short_id_can_still_be_told() {
    assert_eq!(zoba_id("bPS6C").to_string(), "bPS6Cpen");
    assert_eq!(zoba_id("O4cn2m").to_string(), "O4cn2men");
    assert_eq!(zoba_id("").to_string().len(), 8);
    // Anything else gets one that is made up, but always the same.
    assert_eq!(zoba_id("a/b"), zoba_id("a/b"));
    assert_ne!(zoba_id("a/b"), zoba_id("a/c"));
}

#[test]
fn no_two_nodes_get_the_same_id() {
    let all = ids(&["a", "a", "a0000pen", "b"]);
    assert_eq!(all.iter().collect::<HashSet<_>>().len(), 4);
    assert_eq!(all, ids(&["a", "a", "a0000pen", "b"]), "the same each time");
}

proptest! {
    #![proptest_config(zoba_file::testing::config(128))]

    #[test]
    fn ids_are_never_shared(names in proptest::collection::vec("[a-c0/]{0,8}", 1..12)) {
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        let all = ids(&names);
        prop_assert_eq!(all.iter().collect::<HashSet<_>>().len(), names.len());
    }
}
