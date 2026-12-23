//
//  Zoba
//  reply_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for replies.

use proptest::prelude::*;

use super::*;

#[test]
fn words_come_in_lines_and_pictures_between_them() {
    let mut reply = Reply::text("One");
    reply.say("two");
    reply.say("");
    reply.picture(vec![1, 2], "image/png", (3, 4));
    reply.say("three");
    assert_eq!(
        reply.parts,
        [
            Part::Text("One\ntwo".to_owned()),
            Part::Picture {
                data: vec![1, 2],
                mime: "image/png",
                size: (3, 4),
            },
            Part::Text("three".to_owned()),
        ]
    );
    assert_eq!(reply.words(), "One\ntwo\nthree");
    assert!(!reply.is_error);
    assert!(Reply::error("No").is_error);
}

#[test]
fn a_list_without_items_has_no_heading() {
    let mut reply = Reply::default();
    reply.list("Written:", Vec::<String>::new());
    assert!(reply.parts.is_empty());
    reply.list("Written:", ["a.png", "b.png"]);
    assert_eq!(reply.words(), "Written:\n- a.png\n- b.png");
}

#[test]
fn what_is_too_much_is_cut_at_a_line() {
    let line = "a".repeat(999);
    let mut reply = Reply::text(vec![line.as_str(); 100].join("\n"));
    reply.picture(vec![0], "image/png", (0, 0));
    reply.say("after");
    let short = reply.within_reason();
    let words = short.words();
    assert!(words.starts_with(&line));
    assert!(words.contains("\n… 52000 more letters were left out. Ask for less at a time."));
    // The picture is still there, and what is said after it isn't.
    assert_eq!(short.parts.len(), 3);
    assert!(words.ends_with("\n… 5 more letters were left out. Ask for less at a time."));
}

#[test]
fn there_is_only_so_much_to_look_at() {
    let mut reply = Reply::default();
    for number in 0..5 {
        reply.say(&format!("Picture {number}"));
        reply.picture(vec![number], "image/png", (2_000, 2_000));
    }
    reply.say(&"a".repeat(40_000));
    let short = reply.within_reason();
    let pictures = short
        .parts
        .iter()
        .filter(|part| matches!(part, Part::Picture { .. }));
    assert_eq!(pictures.count(), 3);
    let words = short.words();
    assert_eq!(
        words.matches("This picture was left out").count(),
        2,
        "{words}"
    );
    assert!(words.contains("Picture 4"));
    // What is left for words is less, too.
    assert!(words.len() < 26_000, "{}", words.len());
    // One that is very big is still better than none.
    let mut one = Reply::default();
    one.picture(vec![0], "image/png", (8_000, 8_000));
    assert_eq!(one.clone().within_reason(), one);
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 64,
        rng_seed: proptest::test_runner::RngSeed::Fixed(20_261_224),
        ..ProptestConfig::default()
    })]

    /// Short replies stay as they are, and long ones keep their start.
    #[test]
    fn replies_are_never_much_longer_than_the_limit(
        lines in proptest::collection::vec("[é…a-z ]{0,40}", 1..40),
        times in 1usize..120,
    ) {
        let whole = lines.join("\n").repeat(times);
        let reply = Reply::text(whole.clone());
        let short = reply.clone().within_reason();
        let words = short.words();
        if whole.len() <= MOST {
            prop_assert_eq!(short, reply);
        } else {
            prop_assert!(words.len() <= MOST + 80);
            let (kept, _) = words.rsplit_once("\n… ").unwrap();
            prop_assert!(whole.starts_with(kept));
        }
    }
}
