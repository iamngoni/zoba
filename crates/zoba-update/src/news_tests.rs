//
//  Zoba
//  news_tests.rs
//
//  Created by Ngonidzashe Mangudya on 29/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use proptest::prelude::*;
use zoba_file::testing::config;

use super::*;

#[test]
fn every_version_says_what_is_new_in_it() {
    let all = own_news();
    let count = serde_json::from_str::<Vec<Value>>(OWN).unwrap().len();
    assert_eq!(all.len(), count, "each of them can be read");
    // A Zoba can't come out without words about it.
    assert_eq!(all[0].version, Version::OWN);
    for pair in all.windows(2) {
        assert!(pair[0].version > pair[1].version);
        assert!(pair[0].date >= pair[1].date);
    }
    for news in &all {
        let version = news.version;
        assert!(news.about.ends_with('.'), "{version}");
        assert_eq!(news.date.len(), 10, "{version}");
        for item in news.parts().iter().flat_map(|(_, items)| *items) {
            assert!(!item.title.ends_with('.'), "{}", item.title);
            assert!(item.words.ends_with('.'), "{}", item.title);
        }
    }
    assert!(!all[0].new.is_empty() || !all[0].better.is_empty());
}

#[test]
fn what_nobody_understands_is_left_out() {
    let all = read(
        br#"[{"version": "0.3.0", "about": "Old.", "later": 1},
             {"version": "soon"}, 7, {"about": "No version."},
             {"version": "0.4.0", "new": [{"title": "A", "words": "B."}]}]"#,
    );
    let versions: Vec<_> = all.iter().map(|own| own.version.to_string()).collect();
    assert_eq!(versions, ["0.4.0", "0.3.0"]);
    assert_eq!(all[0].parts()[0].1.len(), 1);
    assert_eq!(read(b"{}"), []);
    assert_eq!(read(b"not at all"), []);
}

proptest! {
    #![proptest_config(config(256))]

    #[test]
    fn anything_can_be_read(bytes in proptest::collection::vec(any::<u8>(), 0..200)) {
        let _ = read(&bytes);
    }

    #[test]
    fn the_newest_is_first(numbers in proptest::collection::vec(any::<[u32; 3]>(), 0..12)) {
        let all: Vec<_> = numbers
            .iter()
            .map(|[a, b, c]| serde_json::json!({"version": format!("{a}.{b}.{c}")}))
            .collect();
        let news = read(&serde_json::to_vec(&all).unwrap());
        prop_assert_eq!(news.len(), numbers.len());
        prop_assert!(news.is_sorted_by(|one, next| one.version >= next.version));
    }
}
