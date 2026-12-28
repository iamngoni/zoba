//
//  Zoba
//  home_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use serde_json::json;

use crate::{
    look::Wanted,
    shots::{Shot, dueo},
    testing::rect,
};

/// Designs that somebody had open, with pictures of them.
pub(super) fn after_work(shot: &mut Shot) {
    let clock = shot.room.clock.clone();
    shot.open("dueo-mobile.zob", &dueo());
    clock.advance(60_000);
    shot.open(
        "site.zob",
        &[
            json!({"id": "hero0000", "type": "frame", "w": 1440, "h": 900, "fill": "#1D3B33",
                "children": [{"id": "words000", "type": "text", "text": "Rent, sorted.",
                    "size": 120, "weight": 700, "fill": "#F3F8F5", "x": 120, "y": 360}]}),
        ],
    );
    clock.advance(60_000);
    shot.open("empty.zob", &[]);
    for _ in 0..3 {
        shot.press("cmd-w");
    }
    shot.settle();
}

#[test]
fn the_start_screen_shows_what_there_was() {
    for (wanted, name) in [(Wanted::Dark, "home-dark"), (Wanted::Light, "home-light")] {
        let mut shot = Shot::new(wanted, (1440.0, 900.0));
        after_work(&mut shot);
        shot.take(name);
        assert!(shot.says("dueo-mobile.zob") && shot.says("site.zob"));
        let covers = shot.with(|shell, _, cx| shell.read(cx).home.read(cx).covers());
        assert_eq!(covers, 2, "an empty one has nothing to show");
    }
}

#[test]
fn the_first_time_there_is_nothing_yet() {
    let mut shot = Shot::new(Wanted::Light, (1200.0, 700.0));
    shot.settle();
    shot.take("home-first");
    assert!(!shot.has(("recent", 0_usize)));
    assert!(!shot.has("tool/Move"), "there is nothing to draw on");
    // And a design is one click away.
    shot.click("home/new");
    shot.settle();
    assert_eq!(shot.label("tab/0"), "Untitled.zob");
    assert!(shot.has("tool/Move"));
}

#[test]
fn a_design_is_opened_again() {
    let mut shot = Shot::blind();
    shot.open("home.zob", &[rect("one00000", 0.0, 0.0, 50.0, 50.0)]);
    assert!(!shot.has("home/new"));
    shot.press("cmd-w");
    shot.settle();
    assert_eq!(shot.label(("recent", 0_usize)), "home.zob");
    shot.click(("recent", 0_usize));
    shot.settle();
    assert_eq!(shot.label("tab/0"), "home.zob");
    // One that is gone says so.
    shot.press("cmd-w");
    std::fs::remove_file(shot.room.folder.join("home.zob")).unwrap();
    shot.settle();
    shot.click(("recent", 0_usize));
    shot.settle();
    assert!(!shot.has("tab/0"));
    assert!(shot.label("message").contains("home.zob"));
}
