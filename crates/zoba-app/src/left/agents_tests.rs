//
//  Zoba
//  agents_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use serde_json::json;
use zoba_engine::Event;

use crate::{
    shots::{Shot, dueo, have_claude_work},
    testing::{change, claude, rect},
};

/// Says that an agent is at work in a design.
fn told(shot: &mut Shot, design: &zoba_engine::Design) {
    let event = Event::Working(design.clone());
    shot.with(|shell, window, cx| {
        shell.update(cx, |shell, cx| shell.hear(&event, window, cx));
    });
}

#[test]
fn an_agent_is_listed_with_what_it_does() {
    let mut shot = Shot::blind();
    assert!(!shot.has(("agent", 0_usize)));
    let design = shot.open("dueo.zob", &dueo());
    have_claude_work(&design);
    told(&mut shot, &design);
    let label = shot.label(("agent", 0_usize));
    assert_eq!(label, "Claude: Drawing Bills in this file");
    // From another file it says which one it is.
    shot.open("other.zob", &[rect("one00000", 0.0, 0.0, 50.0, 50.0)]);
    let label = shot.label(("agent", 0_usize));
    assert_eq!(label, "Claude: Drawing Bills in dueo.zob");
    // A click goes there.
    shot.click(("agent", 0_usize));
    let title = shot.board();
    let title = shot.with(|_, _, cx| title.read(cx).title());
    assert_eq!(title, "dueo.zob");
}

#[test]
fn the_last_change_of_an_agent_is_taken_back() {
    let mut shot = Shot::blind();
    let design = shot.open("home.zob", &[rect("one00000", 0.0, 0.0, 50.0, 50.0)]);
    change(&design, &claude(), "one00000", &json!({"w": 80}));
    let id = zoba_doc::testing::id("one00000");
    design.work(&claude(), vec![id], "Drawing");
    told(&mut shot, &design);
    // Somebody else changes something after that.
    shot.pick(&["one00000"]);
    shot.press("right");
    shot.click(("agent/undo", 0_usize));
    let keys = shot.keys("one00000");
    assert_eq!([&keys["w"], &keys["x"]], [50, 1], "{keys}");
    // The same from another file.
    change(&design, &claude(), "one00000", &json!({"h": 90}));
    shot.open("other.zob", &[]);
    told(&mut shot, &design);
    shot.click(("agent/undo", 0_usize));
    assert_eq!(crate::testing::keys(&design, "one00000")["h"], json!(50));
}
