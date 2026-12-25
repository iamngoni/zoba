//
//  Zoba
//  tree_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for what a browser says about a page.

use serde_json::json;

use super::*;
use crate::testing::{element, text, turned};

#[test]
fn what_no_browser_would_say_is_no_page() {
    assert!(read(json!({}), Vec::new()).is_none());
    let nobody = json!({"documents": [], "strings": []});
    assert!(read(nobody, Vec::new()).is_none());
}

#[test]
fn nothing_of_what_is_folded_away_is_there() {
    let own = turned(
        "<div style='padding:20px'><details><summary>More</summary>Folded words <b>and more</b>
           <details open><summary>Inner</summary>Deeper</details></details>
         <details open><summary>Open</summary><details><summary>Closed</summary>Gone</details></details>
         <div hidden=until-found>Until found</div>
         <div style='content-visibility:hidden;height:20px'>Never drawn</div><p style='margin:0'>Below</p></div>",
    );
    let names = own.names().join("; ");
    for word in ["More", "Open", "Closed", "Below"] {
        assert!(names.contains(word), "{word} in {names}");
    }
    for word in [
        "Folded", "and more", "Inner", "Deeper", "Gone", "Until", "Never",
    ] {
        assert!(!names.contains(word), "{word} in {names}");
    }
    own.is_like("folded", 0.015);
}

#[test]
fn words_of_an_element_are_in_order() {
    let mut own = element("p", [0.0; 4], &[]);
    let mut link = element("a", [0.0; 4], &[]);
    link.kids = vec![text("in it ", [0.0; 4], &[])];
    own.kids = vec![
        text("Words ", [0.0; 4], &[]),
        Kid::Element(link),
        text("and after", [0.0; 4], &[]),
    ];
    assert_eq!(own.words(80), "Words in it and after");
    assert_eq!(own.words(8), "Words in");
    let mut count = 0;
    own.walk(&mut |_| count += 1);
    assert_eq!(count, 2);
}
