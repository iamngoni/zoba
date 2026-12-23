//
//  Zoba
//  named_tests.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for versions with names.

use serde_json::json;
use tempfile::tempdir;
use zoba_doc::testing::design;

use super::*;
use crate::past::{Lost, Past};

fn at(x: u32) -> Document {
    design(&[json!({"id": "card0001", "type": "rect", "x": x})])
}

fn named(revision: u64, name: &str) -> Named {
    Named {
        revision,
        at: 1_798_026_000_000,
        name: name.into(),
        by: Author::User,
    }
}

#[test]
fn a_version_is_kept_under_its_name() {
    let folder = tempdir().unwrap();
    let folder = &folder.path().join("design");
    assert_eq!(all(folder), []);
    add(folder, &at(7), named(7, "Before the redesign")).unwrap();
    add(folder, &at(3), named(3, "First")).unwrap();
    add(folder, &at(7), named(7, "Old look")).unwrap();
    assert_eq!(all(folder), [named(3, "First"), named(7, "Old look")]);
    let past = Past::of(folder).unwrap();
    assert_eq!(past.version(7), Ok(at(7)));
    assert_eq!(past.version(5), Err(Lost::Gone(5)));
    assert_eq!(past.parts, []);

    assert!(remove(folder, 7).unwrap());
    assert!(!remove(folder, 7).unwrap());
    assert_eq!(all(folder), [named(3, "First")]);
    let past = Past::of(folder).unwrap();
    assert_eq!(past.version(7), Err(Lost::Gone(7)));
}
