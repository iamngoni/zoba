//
//  Zoba
//  inspector_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use serde_json::json;

use super::*;
use crate::{
    shots::{Shot, dueo},
    testing::{change, claude, rect},
};

#[test]
fn it_is_about_what_is_selected() {
    let mut shot = Shot::with_design(&dueo());
    shot.pick(&["billrent"]);
    assert_eq!(shot.label("component"), "Go to Bill row");
    assert_eq!(shot.value("part.label.0"), "Rent");
    assert_eq!(shot.label("export/these"), "Export this layer");
    shot.pick(&["billrent", "billelec"]);
    assert_eq!(shot.label("export/these"), "Export these 2 layers");
    assert_eq!(shot.value("part.label.0"), "Mixed");
    shot.click("component");
    assert_eq!(shot.picked(), ["billrow1"]);
}

#[test]
fn it_says_who_changed_a_layer_last() {
    let mut shot = Shot::blind();
    let design = shot.open("home.zob", &[rect("one00000", 0.0, 0.0, 50.0, 50.0)]);
    change(&design, &claude(), "one00000", &json!({"w": 80}));
    shot.with(|shell, _, cx| {
        let board = shell.read(cx).board().cloned().unwrap();
        board.update(cx, Board::catch_up);
    });
    shot.pick(&["one00000"]);
    shot.press("right");
    let told = |shot: &mut Shot| {
        shot.with(|shell, _, cx| {
            let own = shell.read(cx).inspector().read(cx);
            let all = own.changes.iter();
            all.map(|note| format!("{} {}", note.by, note.what))
                .collect::<Vec<_>>()
        })
    };
    let all = told(&mut shot);
    assert_eq!(all[1], "Claude Changed something", "{all:?}");
    assert!(all[0].ends_with("Moved a rectangle"), "{all:?}");
    // Each leads to what it did.
    let label = shot.label(("last", 1_usize));
    assert!(label.starts_with("Claude changed something, "), "{label}");
    shot.click(("last", 1_usize));
    assert_eq!(shot.label("history/title"), "Changed something");
    shot.press("escape");
    // Without any layer it is about all of the design.
    shot.hand(|hand| hand.pick(Vec::new()));
    assert_eq!(told(&mut shot), all);
    // Another design has other changes.
    shot.open("other.zob", &[]);
    let other = told(&mut shot);
    assert!(other.iter().all(|own| !own.contains("Moved")), "{other:?}");
}

#[test]
fn it_is_about_the_page_when_nothing_is_selected() {
    let mut shot = Shot::with_design(&dueo());
    assert!(shot.says("Page 1"));
    assert_eq!(shot.label("export/these"), "Export all screens");
    assert_eq!(shot.value("page.background"), "");
    shot.click("page.background/color");
    assert!(shot.has("paintbox"));
    shot.click("paint.tint");
    shot.write("#101418");
    shot.press("enter");
    let background = |shot: &mut Shot| {
        let page = shot.doc().pages()[0].clone();
        page.background
            .map(|own| own.literal().unwrap().to_string())
    };
    assert_eq!(background(&mut shot).as_deref(), Some("#101418"));
    shot.press("escape");
    assert!(!shot.has("paintbox"));
    shot.hover("page.background");
    shot.click("page.background/remove");
    assert_eq!(background(&mut shot), None);
    shot.pick(&["billrent"]);
    assert!(!shot.has("page.background"));
}

#[test]
fn a_change_goes_on_in_a_sentence() {
    assert_eq!(small_first("Moved a rectangle"), "moved a rectangle");
    assert_eq!(small_first("PDF pages"), "PDF pages");
    assert_eq!(small_first(""), "");
}
