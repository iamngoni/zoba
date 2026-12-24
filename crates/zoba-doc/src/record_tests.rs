//
//  Zoba
//  record_tests.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use proptest::{prelude::*, test_runner::RngSeed};
use zoba_file::{AssetData, IdMaker};

use super::*;
use crate::{
    At, Draft, Users,
    testing::{PAGE, blank, design, edits, id, map, path, play},
};

/// A record after it has been a line of text.
fn as_text(record: &JsonMap) -> JsonMap {
    let line = serde_json::to_string(record).expect("a line");
    assert!(!line.contains('\n'));
    serde_json::from_str(&line).expect("the same again")
}

fn again(before: &Document, delta: &Delta) -> Document {
    let record = as_text(&delta.record(Asset::clone));
    before
        .replay(&record, |asset| asset)
        .unwrap_or_else(|error| panic!("{error} in {record:?}"))
}

#[test]
fn writes_down_only_what_changed() {
    let before = design(&[
        json!({"id": "a0000001", "type": "frame", "children": [{"id": "a1000001", "type": "text", "text": "Hi"}]}),
        json!({"id": "b0000001", "type": "rect"}),
    ]);
    let mut draft = Draft::with_ids(&before, IdMaker::seeded(3));
    draft
        .update(&path("a1000001"), &map(&json!({"text": "Hello"})))
        .expect("new words");
    draft
        .remove(&path("b0000001"), Users::Refuse)
        .expect("one less");
    let (after, delta) = draft.finish();
    let record = delta.record(Asset::clone);
    assert_eq!(
        Json::Object(record),
        json!({
            "layers": [{"layer": "a1000001", "in": "a0000001", "type": "text", "text": "Hello"}],
            "gone layers": ["b0000001"],
            "order": {PAGE: ["a0000001"]},
        })
    );
    assert_eq!(again(&before, &delta), after);
}

#[test]
fn writes_down_the_lists_of_a_design() {
    let mut draft = Draft::with_ids(&blank(), IdMaker::seeded(3));
    draft.rename("Bills");
    draft
        .set_vars(&map(
            &json!({"accent": {"light": "#2E49EE", "dark": "#9FB0FF"}, "gap": 12}),
        ))
        .expect("variables");
    draft.add_page("Second", Some(0));
    draft
        .add_library("kit", "kits/base.zob")
        .expect("a library");
    let (after, delta) = draft.finish();
    let made = again(&blank(), &delta);
    assert_eq!(made, after);
    assert_eq!(made.name().as_ref(), "Bills");
    assert_eq!(made.pages().len(), 2);

    let mut empty = Draft::with_ids(&after, IdMaker::seeded(4));
    empty.remove_var("accent").expect("one less");
    empty.remove_var("gap").expect("none left");
    let (after, delta) = empty.finish();
    assert_eq!(
        Json::Object(delta.record(Asset::clone)),
        json!({"vars": []})
    );
    assert_eq!(again(&made, &delta), after);
}

#[test]
fn can_keep_pictures_elsewhere() {
    let mut draft = Draft::with_ids(&blank(), IdMaker::seeded(3));
    let picture = draft.add_asset(Asset::picture("a.png", "image/png", (2, 1), vec![1, 2, 3]));
    draft.add_asset(Asset::text("dots.js", "text/javascript", "// dots"));
    let (after, delta) = draft.finish();
    let mut stored = Vec::new();
    let record = delta.record(|asset| {
        let mut asset = asset.clone();
        if let AssetData::Bytes(bytes) = &asset.data {
            stored.push(bytes.clone());
            asset.data = AssetData::Stored("first".into());
        }
        asset
    });
    let line = serde_json::to_string(&record).expect("a line");
    assert!(line.contains(r#""w":2,"h":1,"stored":"first""#), "{line}");
    let made = blank().replay(&as_text(&record), |mut asset| {
        if let AssetData::Stored(name) = &asset.data {
            assert_eq!(&**name, "first");
            asset.data = AssetData::Bytes(stored[0].clone());
        }
        asset
    });
    assert_eq!(made.expect("a design"), after);

    let mut less = Draft::with_ids(&after, IdMaker::seeded(3));
    less.review();
    let mut without = after.clone();
    without.assets.remove(&picture);
    let delta = Delta::between(&after, &without);
    assert_eq!(
        Json::Object(delta.record(Asset::clone)),
        json!({"gone assets": [picture.as_str()]})
    );
    assert_eq!(again(&after, &delta), without);
}

#[test]
fn says_when_a_record_is_damaged() {
    let wrong = |record: Json| {
        let made = blank().replay(&map(&record), |asset| asset);
        made.expect_err("damage").to_string()
    };
    for record in [
        json!({"layers": 3}),
        json!({"layers": ["x"]}),
        json!({"layers": [{"layer": "short"}]}),
        json!({"gone layers": ["short"]}),
        json!({"gone layers": {}}),
        json!({"gone assets": [3]}),
        json!({"order": []}),
        json!({"order": {"nowhere": []}}),
        json!({"order": {PAGE: ["x"]}}),
        json!({"header": [{"zob": "one"}]}),
        json!({"vars": [{"var": "a"}]}),
    ] {
        assert!(!wrong(record).is_empty());
    }
    assert_eq!(
        blank().replay(&JsonMap::new(), |asset| asset),
        Ok(blank()),
        "nothing happened"
    );
}

#[test]
fn keeps_the_layers_of_a_filled_slot_in_order() {
    let mut draft = Draft::with_ids(&blank(), IdMaker::seeded(3));
    draft
        .insert_json(&path(PAGE), At::End, &json!({"id": "card0001", "type": "frame", "name": "Card", "component": true, "children": [{"id": "sl0t0001", "type": "frame", "slot": true}]}))
        .expect("a component");
    draft
        .insert_json(
            &path(PAGE),
            At::End,
            &json!({"id": "u5e00001", "type": "use", "of": "Card"}),
        )
        .expect("a use");
    let before = draft.finish().0;
    let mut draft = Draft::with_ids(&before, IdMaker::seeded(4));
    for name in ["One", "Two"] {
        draft
            .insert_json(
                &path("u5e00001/sl0t0001"),
                At::Start,
                &json!({"type": "text", "text": name}),
            )
            .expect("something in the slot");
    }
    let (after, delta) = draft.finish();
    let made = again(&before, &delta);
    assert_eq!(made, after);
    assert_eq!(made.children(&path("u5e00001/sl0t0001")).len(), 2);
    assert!(made.layer(id("u5e00001")).is_some());
}

proptest! {
    #![proptest_config(ProptestConfig {
        rng_seed: RngSeed::Fixed(24),
        ..ProptestConfig::default()
    })]

    /// Whatever is done to a design, its log gives every version again.
    #[test]
    fn a_log_gives_every_version(edits in edits(30), seed in any::<u64>()) {
        let mut doc = blank();
        let mut made = blank();
        for (index, edit) in edits.iter().enumerate() {
            let Some((after, delta)) = play(&doc, edit, seed.wrapping_add(index as u64)) else {
                continue;
            };
            let record = as_text(&delta.record(Asset::clone));
            made = made.replay(&record, |asset| asset).map_err(|error| TestCaseError::fail(error.to_string()))?;
            prop_assert_eq!(&made, &after);
            prop_assert!(made.check().is_ok());
            doc = after;
        }
    }

    /// Several changes written down as one give the same.
    #[test]
    fn changes_can_be_written_down_together(edits in edits(12), seed in any::<u64>()) {
        let mut doc = blank();
        let mut all = Delta::default();
        for (index, edit) in edits.iter().enumerate() {
            if let Some((after, delta)) = play(&doc, edit, seed.wrapping_add(index as u64)) {
                all = all.then(delta);
                doc = after;
            }
        }
        prop_assert_eq!(again(&blank(), &all), doc);
    }
}

/// What a later version of Zoba writes and this one doesn't know.
#[test]
fn carries_what_it_does_not_know() {
    let read = |more: &str| {
        let file = zoba_file::read(&format!(
            "{{\"zob\":1,\"id\":\"d3s1gn01\",\"name\":\"Test\"{more}\n{{\"page\":\"page0001\",\"name\":\"Page\"}}\n"
        ))
        .expect("a design");
        Document::from_file(file.file)
    };
    let plain = read("}");
    let ours = read("}\n{\"motion\":\"ours\"}");
    let theirs = read(",\"units\":\"mm\"}\n{\"motion\":\"theirs\"}");
    let delta = Delta::between(&plain, &theirs);
    assert!(!delta.is_empty());
    assert_eq!(again(&plain, &delta), theirs);
    assert_eq!(
        delta.apply(&plain, crate::Removing::IfUntouched).doc,
        theirs
    );
    // Both keep theirs, and taking one back leaves the other.
    let both = delta.apply(&ours, crate::Removing::IfUntouched).doc;
    let expected = read(",\"units\":\"mm\"}\n{\"motion\":\"ours\"}\n{\"motion\":\"theirs\"}");
    assert_eq!(both, expected);
    let back = delta.clone().reversed();
    assert_eq!(back.apply(&both, crate::Removing::IfUntouched).doc, ours);
    assert!(delta.then(back).is_empty());
}
