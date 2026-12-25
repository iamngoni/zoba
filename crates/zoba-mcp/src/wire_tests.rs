//
//  Zoba
//  wire_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for what is said between Zoba and an agent's side.

use proptest::{collection::vec, prelude::*, test_runner::RngSeed};
use serde_json::json;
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
fn releases_are_compared_by_their_numbers() {
    assert!(is_older("0.0.9"));
    assert!(!is_older(RELEASE));
    assert!(!is_older("99.0.0"));
    // Nobody releases this, and nothing breaks.
    assert!(is_older("dev"));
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
