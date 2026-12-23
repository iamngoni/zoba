//
//  Zoba
//  id_tests.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for IDs, paths and references.

use std::collections::HashSet;

use proptest::prelude::*;

use super::*;
use crate::testing::{config, id};

#[test]
fn takes_eight_letters_and_digits_only() {
    assert_eq!("h0me1234".parse::<Id>().unwrap().as_str(), "h0me1234");
    for bad in ["", "short", "ninechars", "has spac", "h0me-123", "héllo12"] {
        assert_eq!(bad.parse::<Id>(), Err(NotAnId(bad.into())), "{bad}");
    }
    assert!(
        NotAnId("x".into())
            .to_string()
            .contains("8 letters and digits")
    );
}

#[test]
fn never_repeats_an_id_that_is_taken() {
    let mut maker = IdMaker::seeded(7);
    let mut taken = HashSet::new();
    for _ in 0..2000 {
        let id = maker.next(|id| taken.contains(&id));
        assert!(taken.insert(id));
    }
    // The same seed gives the same IDs, unless one is taken.
    let first = IdMaker::seeded(7).next(|_| false);
    let second = IdMaker::seeded(7).next(|id| id == first);
    assert_ne!(first, second);
    assert_eq!(IdMaker::default().next(|_| false).as_str().len(), 8);
}

#[test]
fn hashes_to_the_same_id_every_time() {
    assert_eq!(Id::from_hash("Xk9f2"), Id::from_hash("Xk9f2"));
    assert_ne!(Id::from_hash("Xk9f2"), Id::from_hash("Xk9f3"));
}

#[test]
fn walks_paths() {
    let path: Path = "r3nt8901/ic0n4567/sh4pe123".parse().unwrap();
    assert_eq!(path.first().as_str(), "r3nt8901");
    assert_eq!(path.last().as_str(), "sh4pe123");
    assert_eq!(path.steps().len(), 3);
    assert_eq!(path.as_id(), None);
    assert_eq!(path.inner().unwrap().to_string(), "ic0n4567/sh4pe123");
    assert_eq!(path.outer().unwrap().to_string(), "r3nt8901/ic0n4567");
    let alone = Path::from(path.first());
    assert_eq!(alone.as_id(), Some(path.first()));
    assert_eq!((alone.inner(), alone.outer()), (None, None));
    assert!(path.starts_with(&alone) && !alone.starts_with(&path));
    assert!("r3nt8901//sh4pe123".parse::<Path>().is_err());
}

#[test]
fn names_assets_after_their_content() {
    let id = AssetId::for_content("Hero Photo (final).png", b"picture");
    assert!(id.as_str().starts_with("hero-photo-final-"), "{id}");
    assert_eq!(
        id,
        AssetId::for_content("Hero Photo (final).png", b"picture")
    );
    assert_ne!(
        id,
        AssetId::for_content("Hero Photo (final).png", b"another")
    );
    assert!(
        AssetId::for_content("…", b"x")
            .as_str()
            .starts_with("asset-")
    );
    assert!(
        AssetId::for_content(&"long".repeat(40), b"x")
            .as_str()
            .len()
            < 60
    );
    for bad in ["", "has space", "../up", &"x".repeat(81)] {
        assert!(bad.parse::<AssetId>().is_err(), "{bad}");
    }
}

#[test]
fn the_name_an_asset_was_given_is_in_its_id() {
    let name = |id: &str| id.parse::<AssetId>().unwrap().name().to_owned();
    assert_eq!(name("dots-13fb5c"), "dots");
    assert_eq!(name("bar-chart-13fb5c"), "bar-chart");
    // Two that would have had the same one.
    assert_eq!(name("dots-13fb5c-2"), "dots");
    // A name can look like that too.
    assert_eq!(name("v-123456-13fb5c-12"), "v-123456");
    // Those that were made by hand have nothing to take off.
    assert_eq!(name("dots"), "dots");
    assert_eq!(name("bar-chart"), "bar-chart");
    assert_eq!(name("chart-2"), "chart-2");
}

proptest! {
    #![proptest_config(config(256))]

    #[test]
    fn paths_and_references_survive_text(steps in proptest::collection::vec(id(), 1..5), library in proptest::option::of("[a-z]{1,8}")) {
        let mut path = Path::from(steps[0]);
        for step in &steps[1..] {
            path = path.join(*step);
        }
        prop_assert_eq!(path.to_string().parse::<Path>().unwrap(), path.clone());
        prop_assert_eq!(path.join_all(&path).steps().len(), steps.len() * 2);
        let reference = Ref { library: library.map(Into::into), id: steps[0] };
        prop_assert_eq!(reference.to_string().parse::<Ref>().unwrap(), reference);
    }
}

#[test]
fn refuses_half_a_reference() {
    assert!("kit:".parse::<Ref>().is_err());
    assert!(":b1llrow2".parse::<Ref>().is_err());
    assert_eq!(
        "b1llrow2".parse::<Ref>().unwrap(),
        Ref::from("b1llrow2".parse::<Id>().unwrap())
    );
}
