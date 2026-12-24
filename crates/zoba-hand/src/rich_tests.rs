//
//  Zoba
//  rich_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use proptest::{prelude::*, sample::Index, test_runner::RngSeed};
use zoba_doc::{TextRun, TextStyle, testing::map};

use super::*;

fn words(text: &str) -> Words {
    Words::plain(text.into(), TextStyle::default())
}

fn rich(json: Json) -> Rich {
    Rich::of(&map(&json), &words("shown"))
}

#[test]
fn it_reads_what_a_layer_says() {
    assert_eq!(rich(json!({"text": "Rent"})).text(), "Rent");
    assert_eq!(rich(json!({"text": {"var": "title"}})).text(), "shown");
    assert_eq!(rich(json!({})).text(), "");
    let two = json!({"runs": [{"text": "Due "}, {"text": "Friday", "weight": 700}]});
    let own = rich(two.clone());
    assert_eq!((own.text().as_str(), own.len()), ("Due Friday", 10));
    assert_eq!(Json::Object(own.keys()), two);
    assert_eq!(Rich::default().keys(), map(&json!({"text": ""})));
}

#[test]
fn what_is_typed_looks_like_what_is_before_it() {
    let mut own = rich(json!({"runs": [{"text": "Due "}, {"text": "Friday", "weight": 700}]}));
    own.replace(4..4, "on ", None);
    own.replace(13..13, "!", None);
    let all = json!({"runs": [{"text": "Due on "}, {"text": "Friday!", "weight": 700}]});
    assert_eq!(Json::Object(own.keys()), all);
    // What replaces words looks like them.
    own.replace(7..14, "Monday", None);
    assert_eq!(
        own.keys()["runs"][1],
        json!({"text": "Monday", "weight": 700})
    );
    own.replace(0..0, "It is ", Some(&map(&json!({"italic": true}))));
    assert_eq!(
        own.keys()["runs"][0],
        json!({"text": "It is ", "italic": true})
    );
    // Nothing is left but the way it looked.
    let len = own.len();
    own.replace(0..len, "", None);
    assert_eq!(own.text(), "");
    assert_eq!(own.len(), 0);
}

#[test]
fn some_of_it_can_look_different() {
    let mut own = rich(json!({"text": "Due on Friday"}));
    let layer = map(&json!({"weight": 400}));
    own.restyle(7..13, &map(&json!({"weight": 700})), &layer);
    let two = json!({"runs": [{"text": "Due on "}, {"text": "Friday", "weight": 700}]});
    assert_eq!(Json::Object(own.keys()), two);
    assert_eq!(own.shared(&(8..10)), map(&json!({"weight": 700})));
    assert_eq!(own.shared(&(3..10)), map(&json!({"weight": null})));
    assert_eq!(own.shared(&(0..5)), JsonMap::new());
    assert_eq!(own.shared(&(9..9)), map(&json!({"weight": 700})));
    // Back to what the layer says, one way or the other.
    let mut one = own.clone();
    one.restyle(0..13, &map(&json!({"weight": 400})), &layer);
    assert_eq!(Json::Object(one.keys()), json!({"text": "Due on Friday"}));
    own.restyle(0..13, &map(&json!({"weight": null})), &layer);
    assert_eq!(own, one);
    assert!(is_style("weight") && is_style("fill") && !is_style("x"));
}

#[test]
fn capitals_can_take_more_room() {
    let own = rich(json!({"runs": [{"text": "groß "}, {"text": "an", "weight": 700}]}));
    let mut shown = words("");
    let run = |text: &str| TextRun {
        text: text.into(),
        style: TextStyle::default().into(),
    };
    shown.runs = vec![run("GROSS "), run("AN")];
    assert_eq!(own.shown(0, &shown), 0);
    assert_eq!(own.shown(7, &shown), 7);
    assert_eq!(own.shown(8, &shown), 8);
    assert_eq!(own.stored(7, &shown), 7);
    assert_eq!(own.stored(8, &shown), 8);
    assert_eq!(own.stored(99, &shown), 8);
    assert_eq!(own.shown(99, &shown), 8);
}

fn any_text() -> impl Strategy<Value = String> {
    prop::collection::vec(prop::sample::select(vec!["a", "é", "👩‍🚀", " ", "ß"]), 0..6)
        .prop_map(|all| all.concat())
}

fn boundary(text: &str, at: Index) -> usize {
    let mut at = at.index(text.len() + 1);
    while !text.is_char_boundary(at) {
        at -= 1;
    }
    at
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 300,
        rng_seed: RngSeed::Fixed(24),
        ..ProptestConfig::default()
    })]

    /// Whatever is done to it, it says what plain text would say, and reads
    /// back as it was written.
    #[test]
    fn it_says_what_plain_text_would(
        start in any_text(),
        steps in prop::collection::vec(
            (any::<Index>(), any::<Index>(), prop::option::of(any_text()), 1_i32..4),
            1..12,
        ),
    ) {
        let mut plain = start.clone();
        let mut own = rich(json!({"text": start}));
        for (a, b, text, weight) in steps {
            let (a, b) = (boundary(&plain, a), boundary(&plain, b));
            let range = a.min(b)..a.max(b);
            if let Some(text) = text {
                plain.replace_range(range.clone(), &text);
                own.replace(range, &text, None);
            } else {
                let keys = map(&json!({"weight": weight * 100}));
                own.restyle(range.clone(), &keys, &map(&json!({"weight": 100})));
                if !range.is_empty() && weight != 1 {
                    prop_assert_eq!(own.shared(&range), keys);
                }
            }
            prop_assert_eq!(own.text(), plain.clone());
            let keys = own.keys();
            prop_assert_eq!(Rich::of(&keys, &words("")).text(), plain.clone());
            for pair in own.runs.windows(2) {
                prop_assert_ne!(&pair[0].1, &pair[1].1);
            }
        }
    }
}
