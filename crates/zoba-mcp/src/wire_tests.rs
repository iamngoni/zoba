//
//  Zoba
//  wire_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for what is said between Zoba and an agent's side.

use std::os::unix::fs::{PermissionsExt as _, symlink};

use proptest::{collection::vec, prelude::*, test_runner::RngSeed};
use serde_json::json;
use tempfile::tempdir;
use zoba_doc::testing::map;

use super::*;

fn heard<T: DeserializeOwned>(text: &str) -> io::Result<Option<T>> {
    hear(&mut text.as_bytes())
}

#[test]
fn a_reply_becomes_an_answer() {
    let mut reply = Reply::text("Here it is");
    reply.picture(vec![1, 2, 3], "image/png", (1, 1));
    let picture = Said::Picture {
        data: "AQID".to_owned(),
        mime: "image/png".to_owned(),
    };
    let expected = Answer {
        parts: vec![Said::Text("Here it is".to_owned()), picture],
        is_error: false,
    };
    assert_eq!(Answer::from(reply), expected);
    assert!(Answer::from(Reply::error("no")).is_error);
    for word in [Word::Begun(7), Word::Closing(7), Word::Done(7, expected)] {
        assert_eq!(word.id(), 7);
        let mut line = Vec::new();
        say(&mut line, &word).unwrap();
        assert_eq!(hear::<Word>(&mut line.as_slice()).unwrap(), Some(word));
    }
}

#[test]
fn whoever_leaves_says_nothing_more() {
    assert!(heard::<Call>("").unwrap().is_none());
    // Not even when it can be guessed what it was going to be.
    let half = r#"{"id": 1, "tool": "read", "args": {}}"#;
    assert!(heard::<Call>(half).unwrap().is_none());
    assert_eq!(heard::<Call>(&format!("{half}\n")).unwrap().unwrap().id, 1);
    assert!(heard::<Call>("GET / HTTP/1.1\n").is_err());
}

#[test]
fn a_newer_zoba_may_say_more() {
    let hello =
        r#"{"zoba": 1, "release": "9.0", "name": "Claude", "folder": null, "mood": "good"}"#;
    let hello: Hello = heard(&format!("{hello}\n")).unwrap().unwrap();
    assert_eq!((hello.name.as_str(), hello.folder), ("Claude", None));
    let word: Word = heard("{\"done\": [3, {\"parts\": [], \"took\": 5}]}\n")
        .unwrap()
        .unwrap();
    assert_eq!(word, Word::Done(3, Answer::default()));
}

#[test]
fn a_socket_is_beside_everything_else_unless_that_is_too_long() {
    let folder = Path::new("/Users/someone/Library/Application Support/Zoba");
    assert_eq!(way_in(folder).unwrap(), folder.join("agents.sock"));
    let kept = tempdir().unwrap();
    let long = kept.path().join("a".repeat(100));
    fs::create_dir(&long).unwrap();
    let path = way_in(&long).unwrap();
    assert!(path.as_os_str().len() <= LONGEST);
    assert_eq!(way_in(&long).unwrap(), path);
    let other = kept.path().join("b".repeat(100));
    fs::create_dir(&other).unwrap();
    assert_ne!(way_in(&other).unwrap(), path);
    // Nobody else can put a socket of theirs there.
    let own = path.parent().unwrap();
    let mode = fs::metadata(own).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o700);
    assert!(
        way_in(&kept.path().join("c".repeat(100))).is_err(),
        "it isn't there"
    );
}

#[test]
fn a_folder_others_can_use_is_not_trusted() {
    let kept = tempdir().unwrap();
    let own = fs::metadata(kept.path()).unwrap().uid();
    let at = |name: &str| kept.path().join(name);
    private(&at("new"), own).unwrap();
    private(&at("new"), own).unwrap();
    fs::set_permissions(at("new"), fs::Permissions::from_mode(0o770)).unwrap();
    assert!(private(&at("new"), own).is_err(), "others can use it");
    fs::write(at("file"), "").unwrap();
    assert!(private(&at("file"), own).is_err(), "it isn't a folder");
    fs::create_dir(at("mine")).unwrap();
    fs::set_permissions(at("mine"), fs::Permissions::from_mode(0o700)).unwrap();
    symlink(at("mine"), at("link")).unwrap();
    assert!(private(&at("link"), own).is_err(), "it leads elsewhere");
    let error = private(&at("mine"), own + 1).unwrap_err();
    assert!(
        error
            .to_string()
            .ends_with("mine isn't a folder only you can use")
    );
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 128,
        rng_seed: RngSeed::Fixed(24),
        ..ProptestConfig::default()
    })]

    /// Whatever is said comes across, one after the other.
    #[test]
    fn lines_come_across(texts in vec(".*", 0..5), ids in vec(any::<u64>(), 5)) {
        let calls = texts.iter().zip(&ids).map(|(text, id)| Call {
            id: *id,
            tool: text.clone(),
            args: map(&json!({"code": text, "at": [1.5, null]})),
        });
        let mut line = Vec::new();
        for call in calls {
            say(&mut line, &call).unwrap();
        }
        prop_assert_eq!(line.split(|byte| *byte == b'\n').count(), texts.len() + 1);
        let mut from = line.as_slice();
        for (text, id) in texts.iter().zip(&ids) {
            let call: Call = hear(&mut from).unwrap().unwrap();
            prop_assert_eq!(call.id, *id);
            prop_assert_eq!(&call.tool, text);
            prop_assert_eq!(call.args, map(&json!({"code": text, "at": [1.5, null]})));
        }
        prop_assert!(hear::<Call>(&mut from).unwrap().is_none());
    }
}
