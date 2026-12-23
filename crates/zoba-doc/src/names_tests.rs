//
//  Zoba
//  names_tests.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use proptest::prelude::*;
use zoba_file::testing;

use super::*;

#[test]
fn counts_the_letters_that_differ() {
    assert_eq!(distance("", ""), 0);
    assert_eq!(distance("label", "Label"), 0);
    assert_eq!(distance("labl", "label"), 1);
    assert_eq!(distance("lable", "label"), 1, "a swap is one slip");
    assert_eq!(distance("abc", "xyz"), 3);
    assert_eq!(distance("", "abc"), 3);
}

#[test]
fn guesses_what_was_meant() {
    let names = ["label", "amount", "Bill row", "icon"];
    assert_eq!(did_you_mean("labl", names), ". Did you mean `label`?");
    assert_eq!(did_you_mean("bill", names), ". Did you mean `Bill row`?");
    assert_eq!(did_you_mean("xyzzyx", names), "");
    assert_eq!(
        did_you_mean("item", ["item1", "item2"]),
        ". Did you mean `item1` or `item2`?"
    );
    assert_eq!(
        did_you_mean("item", ["item1", "item2", "item3", "item4"]),
        ". Did you mean `item1`, `item2` or `item3`?"
    );
}

proptest! {
    #![proptest_config(testing::config(256))]

    #[test]
    fn distance_behaves_like_one(a in "[a-d]{0,6}", b in "[a-d]{0,6}") {
        prop_assert_eq!(distance(&a, &b), distance(&b, &a));
        prop_assert_eq!(distance(&a, &b) == 0, a == b);
        prop_assert!(distance(&a, &b) <= a.len().max(b.len()));
    }
}
