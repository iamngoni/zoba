//
//  Zoba
//  pages_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use crate::{shots::Shot, testing::rect};

/// The pages, with a star before the one that is shown.
fn pages(shot: &mut Shot) -> Vec<String> {
    shot.hand(|hand| {
        let now = hand.page();
        let doc = hand.view().doc().clone();
        let name = |page: &zoba_file::Page| {
            let star = if page.id == now { "*" } else { "" };
            format!("{star}{}", page.name)
        };
        doc.pages().iter().map(name).collect()
    })
}

fn id(shot: &mut Shot, at: usize) -> String {
    shot.hand(|hand| format!("page/{}", hand.view().doc().pages()[at].id))
}

#[test]
fn pages_are_added_named_and_gone_through() {
    let mut shot = Shot::with_design(&[rect("one00000", 0.0, 0.0, 50.0, 50.0)]);
    shot.click("add/page");
    assert_eq!(pages(&mut shot), ["Page 1", "*Page 2"]);
    let (first, second) = (id(&mut shot, 0), id(&mut shot, 1));
    shot.click(first.clone());
    assert_eq!(pages(&mut shot), ["*Page 1", "Page 2"]);
    shot.click_twice(second);
    shot.write("Phones");
    shot.press("enter");
    assert_eq!(pages(&mut shot)[1], "*Phones");
    // An empty name isn't one.
    shot.click_twice(first);
    shot.press("cmd-a backspace enter");
    assert_eq!(pages(&mut shot)[0], "*Page 1");
}

#[test]
fn a_page_has_a_menu() {
    let mut shot = Shot::with_design(&[rect("one00000", 0.0, 0.0, 50.0, 50.0)]);
    let own = id(&mut shot, 0);
    shot.click_right(own.clone());
    shot.choose("Duplicate");
    assert_eq!(pages(&mut shot).len(), 2);
    shot.click_right(own.clone());
    shot.choose("Move down");
    assert_eq!(id(&mut shot, 1), own);
    shot.click_right(own.clone());
    shot.choose("Move up");
    assert_eq!(id(&mut shot, 0), own);
    shot.click_right(own.clone());
    shot.choose("Rename");
    shot.write("Start");
    shot.press("enter");
    assert!(pages(&mut shot)[0].ends_with("Start"));
    shot.click_right(own.clone());
    shot.choose("Delete");
    assert_eq!(pages(&mut shot).len(), 1);
    // The last one stays.
    let last = id(&mut shot, 0);
    shot.click_right(last.clone());
    shot.choose("Delete");
    assert_eq!(id(&mut shot, 0), last);
}
