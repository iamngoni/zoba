//
//  Zoba
//  merge_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for putting two versions of a design together.

use std::path::PathBuf;

use proptest::{prelude::*, test_runner::RngSeed};
use serde_json::{Value as Json, json};
use tempfile::{TempDir, tempdir};
use zoba_doc::testing::{design, edits, play};

use super::*;

struct Sides {
    kept: TempDir,
}

impl Sides {
    fn new(base: Option<&Document>, ours: &Document, theirs: &Document) -> Self {
        let kept = tempdir().unwrap();
        let sides = Self { kept };
        let text = |doc: &Document| zoba_file::write(&doc.to_file(|_| true));
        fs::write(sides.at("base"), base.map_or_default(text)).unwrap();
        fs::write(sides.at("ours"), text(ours)).unwrap();
        fs::write(sides.at("theirs"), text(theirs)).unwrap();
        sides
    }

    fn at(&self, name: &str) -> PathBuf {
        self.kept.path().join(name)
    }

    fn merge(&self) -> Result<bool, String> {
        let done = merge(&self.at("base"), &self.at("ours"), &self.at("theirs"))?;
        Ok(done == ExitCode::SUCCESS)
    }

    fn result(&self) -> Document {
        let text = fs::read_to_string(self.at("ours")).unwrap();
        Document::from_file(zoba_file::read(&text).unwrap().file)
    }
}

fn bills(rent: &str, fibre: &str) -> Document {
    design(&[
        json!({"id": "rent0001", "type": "text", "text": rent}),
        json!({"id": "fibre001", "type": "text", "text": fibre}),
    ])
}

fn words(doc: &Document, id: &str) -> Json {
    doc.layer(id.parse().unwrap()).unwrap().to_json()["text"].clone()
}

#[test]
fn both_sides_get_what_they_changed() {
    let base = bills("Rent", "Fibre");
    let ours = bills("Rent $450", "Fibre");
    let theirs = bills("Rent", "Fibre $45");
    let sides = Sides::new(Some(&base), &ours, &theirs);
    assert_eq!(sides.merge(), Ok(true));
    let done = sides.result();
    assert_eq!(words(&done, "rent0001"), "Rent $450");
    assert_eq!(words(&done, "fibre001"), "Fibre $45");
}

#[test]
fn git_hears_when_both_changed_the_same_thing() {
    let base = bills("Rent", "Fibre");
    let ours = bills("Rent $450", "Fibre");
    let theirs = bills("Rent $500", "Fibre $45");
    let sides = Sides::new(Some(&base), &ours, &theirs);
    assert_eq!(sides.merge(), Ok(false));
    let done = sides.result();
    assert_eq!(words(&done, "rent0001"), "Rent $450");
    assert_eq!(words(&done, "fibre001"), "Fibre $45");
}

#[test]
fn what_cannot_be_merged_is_left_alone() {
    let ours = bills("Rent", "Fibre");
    let sides = Sides::new(None, &ours, &ours);
    let before = fs::read(sides.at("ours")).unwrap();
    let why = sides.merge().unwrap_err();
    assert!(why.starts_with("both sides added this design"), "{why}");
    fs::write(sides.at("base"), "not a design").unwrap();
    assert!(sides.merge().unwrap_err().contains("base: "));
    fs::write(sides.at("theirs"), "").unwrap();
    assert!(sides.merge().unwrap_err().ends_with("theirs is empty"));
    fs::remove_file(sides.at("theirs")).unwrap();
    assert!(sides.merge().is_err());
    assert_eq!(fs::read(sides.at("ours")).unwrap(), before);
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 64,
        rng_seed: RngSeed::Fixed(24),
        ..ProptestConfig::default()
    })]

    /// When only one side changed anything, that is what comes out.
    #[test]
    fn a_side_that_did_nothing_changes_nothing(all in edits(12), seed in any::<u64>()) {
        let base = bills("Rent", "Fibre");
        let mut changed = base.clone();
        for (at, edit) in (0..).zip(&all) {
            if let Some((next, _)) = play(&changed, edit, seed.wrapping_add(at)) {
                changed = next;
            }
        }
        let text = |doc: &Document| zoba_file::write(&doc.to_file(|_| true));
        for (ours, theirs) in [(&base, &changed), (&changed, &base)] {
            let (done, kept) = both(&base, ours, theirs);
            prop_assert!(kept.is_empty(), "{kept:?}");
            prop_assert_eq!(text(&done), text(&changed));
        }
    }
}
