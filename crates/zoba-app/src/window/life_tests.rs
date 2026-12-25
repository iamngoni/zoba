//
//  Zoba
//  life_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use serde_json::json;
use zoba_draw::Fonts;

use crate::{
    settings,
    shots::{Shot, dueo, have_claude_work},
    testing::rect,
};

#[test]
fn time_passes() {
    let mut shot = Shot::blind();
    let design = shot.open("dueo.zob", &dueo());
    have_claude_work(&design);
    assert!(!shot.has(("agent", 0_usize)));
    shot.with(|shell, _, cx| shell.update(cx, crate::window::Shell::tick));
    assert!(
        shot.has(("agent", 0_usize)),
        "nobody said so, but it is seen"
    );
}

#[test]
fn a_font_that_arrives_is_used() {
    let mut shot = Shot::with_design(&[json!({"id": "words000", "type": "text",
        "text": "Rent", "font": "Zoba Test Font"})]);
    let view = |shot: &mut Shot| shot.hand(|hand| std::sync::Arc::clone(hand.view()));
    let before = view(&mut shot);
    let fonts: Fonts = shot.room.desk.studio().stock().fonts.clone();
    let own = Fonts::default().version();
    fonts.give_up("Zoba Test Font");
    shot.with(|shell, _, cx| shell.update(cx, |shell, cx| shell.fonts_arrived(cx)));
    let after = view(&mut shot);
    let is_new = !std::sync::Arc::ptr_eq(&before, &after);
    assert_eq!(is_new, fonts.version() != own && fonts.version() > 0);
}

#[test]
fn a_window_that_goes_keeps_what_is_open() {
    let mut shot = Shot::blind();
    let path = shot.room.folder.join("settings.json");
    shot.with(|_, _, cx| settings::open(path.clone(), cx));
    shot.open("first.zob", &[rect("one00000", 0.0, 0.0, 50.0, 50.0)]);
    shot.open("second.zob", &[]);
    shot.click("tab/0");
    shot.with(|shell, window, cx| {
        shell.update(cx, |shell, cx| {
            crate::window::Shell::keep_place(window, cx);
            shell.leave(cx);
        });
        settings::flush(cx);
    });
    let kept = settings::Settings::read(&path);
    let folder = shot.room.folder.clone();
    let both = ["first.zob", "second.zob"].map(|name| folder.join(name));
    assert_eq!((kept.open.as_slice(), kept.front), (&both[..], 0));
    assert_eq!(kept.window.map(|own| own[2]), Some(1280.0));
    assert_eq!(shot.room.desk.engine().designs(), []);
}

#[test]
fn a_window_that_was_at_the_start_screen_is_there_again() {
    let mut shot = Shot::blind();
    let path = shot.room.folder.join("settings.json");
    shot.with(|_, _, cx| settings::open(path.clone(), cx));
    for name in ["first.zob", "second.zob", "third.zob"] {
        shot.open(name, &[]);
    }
    shot.click("tab/1");
    shot.click("tab/home");
    shot.with(|shell, _, cx| {
        shell.update(cx, crate::window::Shell::leave);
        settings::flush(cx);
    });
    let kept = settings::Settings::read(&path);
    assert_eq!((kept.open.len(), kept.front, kept.is_home), (3, 1, true));
    shot.with(|shell, window, cx| {
        shell.update(cx, |shell, cx| shell.open_again(Vec::new(), window, cx));
    });
    shot.settle();
    assert!(shot.find("tab/home").selected() == Some(true) && shot.has("tab/2"));
    // And behind it is what was there.
    shot.press("cmd-w");
    assert!(shot.find("tab/1").selected() == Some(true));
}

#[test]
fn covers_are_made_while_somebody_works() {
    let mut shot = Shot::blind();
    let design = shot.open("home.zob", &[rect("one00000", 0.0, 0.0, 50.0, 50.0)]);
    let folder = crate::covers::folder(shot.room.desk.engine().places());
    let count = || std::fs::read_dir(&folder).map_or(0, Iterator::count);
    assert_eq!(count(), 0);
    let saved = |shot: &mut Shot| {
        let event = zoba_engine::Event::Saved(design.clone());
        shot.with(|shell, window, cx| {
            shell.update(cx, |shell, cx| shell.hear(&event, window, cx));
        });
    };
    saved(&mut shot);
    assert_eq!(count(), 1);
    // Not with every change.
    std::fs::remove_dir_all(&folder).unwrap();
    shot.pick(&["one00000"]);
    shot.press("right");
    saved(&mut shot);
    assert_eq!(count(), 0);
    shot.press("cmd-w");
    shot.settle();
    assert_eq!(count(), 1, "but with the last one");
}
