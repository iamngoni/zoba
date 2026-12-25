//
//  Zoba
//  window_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use zoba_doc::testing::path;

use super::*;
use crate::{
    look::Wanted,
    shots::{Shot, dueo, have_claude_work},
    testing::rect,
};

/// The window as its mockup shows it: Claude works in Bills, and a row of Home
/// is selected.
fn at_work(wanted: Wanted) -> Shot {
    let mut shot = Shot::new(wanted, (1600.0, 1000.0));
    let design = shot.open("dueo-mobile.zob", &dueo());
    have_claude_work(&design);
    shot.with(|shell, window, cx| {
        shell.update(cx, |shell, cx| {
            let changed = Event::Changed {
                design: design.clone(),
                revision: 1,
                by: crate::testing::claude(),
            };
            shell.hear(&changed, window, cx);
            shell.hear(&Event::Working(design.clone()), window, cx);
        });
    });
    shot.with(|shell, _, cx| {
        let board = shell.read(cx).board().cloned().unwrap();
        board.update(cx, |board, cx| {
            board.with(cx, |hand| hand.pick(vec![path("billrent")]));
        });
    });
    shot
}

#[test]
fn the_window_looks_like_its_mockup() {
    for (wanted, name) in [
        (Wanted::Dark, "window-dark"),
        (Wanted::Light, "window-light"),
    ] {
        let image = at_work(wanted).take(name);
        assert_eq!(image.dimensions(), (3200, 2000));
    }
}

fn titles(shot: &mut Shot) -> Vec<String> {
    shot.with(|shell, _, cx| {
        let shell = shell.read(cx);
        let all = shell.boards.iter().enumerate();
        all.map(|(at, (board, _))| {
            let star = if shell.front == Some(at) { "*" } else { "" };
            format!("{star}{}", board.read(cx).title())
        })
        .collect()
    })
}

fn message(shot: &mut Shot) -> Option<String> {
    let there = shot.has("message");
    there.then(|| shot.label("message"))
}

#[test]
fn each_design_has_a_tab() {
    let mut shot = Shot::blind();
    let first = shot.open("first.zob", &[rect("one00000", 0.0, 0.0, 50.0, 50.0)]);
    shot.open("second.zob", &[]);
    shot.open("third.zob", &[]);
    assert_eq!(titles(&mut shot), ["first.zob", "second.zob", "*third.zob"]);
    // One that is open isn't opened twice.
    shot.with(|shell, window, cx| {
        shell.update(cx, |shell, cx| shell.show(first.clone(), window, cx));
    });
    assert_eq!(titles(&mut shot), ["*first.zob", "second.zob", "third.zob"]);
    let engine = shot.room.desk.engine().clone();
    assert_eq!(engine.front(), Some(first));
    shot.click("tab/1");
    assert_eq!(titles(&mut shot)[1], "*second.zob");
    shot.press("ctrl-tab ctrl-tab");
    assert_eq!(titles(&mut shot)[0], "*first.zob");
    shot.press("ctrl-shift-tab");
    assert_eq!(titles(&mut shot)[2], "*third.zob");
    // The one before takes its place.
    shot.press("cmd-w");
    assert_eq!(titles(&mut shot), ["first.zob", "*second.zob"]);
    shot.hover("tab/0");
    shot.click("tab/0/close");
    assert_eq!(titles(&mut shot), ["*second.zob"]);
    shot.press("cmd-w");
    assert!(titles(&mut shot).is_empty());
    assert_eq!(engine.designs(), []);
    assert!(!shot.has("export"));
}

#[test]
fn tools_are_taken_from_the_strip_and_the_keyboard() {
    let mut shot = Shot::with_design(&[rect("one00000", 0.0, 0.0, 50.0, 50.0)]);
    let on = |shot: &mut Shot, id: &'static str| shot.find(id).selected() == Some(true);
    assert!(on(&mut shot, "tool/Move"));
    shot.click("tool/Frame");
    assert!(on(&mut shot, "tool/Frame"));
    shot.press("p");
    assert!(on(&mut shot, "tool/Pen"));
    // One without a button takes the place of the one it is like.
    shot.press("h");
    assert_eq!(shot.label("tool/Move"), "Hand");
    assert!(on(&mut shot, "tool/Move"));
    shot.press("v");
    assert_eq!(shot.label("tool/Move"), "Move");
}

#[test]
fn shapes_are_joined_from_the_strip() {
    let mut shot = Shot::with_design(&[
        rect("one00000", 0.0, 0.0, 50.0, 50.0),
        rect("two00000", 20.0, 20.0, 50.0, 50.0),
    ]);
    shot.click("shape/Union");
    assert!(shot.picked().is_empty(), "there is nothing to join yet");
    shot.press("cmd-a");
    shot.click("shape/Union");
    let picked = shot.picked();
    assert_eq!(picked.len(), 1);
    assert_eq!(shot.keys(&picked[0])["combine"], serde_json::json!("union"));
}

#[test]
fn a_theme_is_looked_at_from_the_strip() {
    let mut shot = Shot::with_design(&[rect("one00000", 0.0, 0.0, 50.0, 50.0)]);
    shot.hand(|hand| {
        hand.edit("Added colours", |draft| {
            let ink = serde_json::json!({"ink": {"light": "#111111", "dark": "#EEEEEE"}});
            draft.set_vars(&zoba_doc::testing::map(&ink))
        });
    });
    assert_eq!(shot.label("mode/mode"), "Mode: light");
    shot.click("mode/mode");
    shot.choose("dark");
    assert_eq!(shot.label("mode/mode"), "Mode: dark");
    // It is only looked at.
    let theme = shot.hand(|hand| hand.view().doc().axes().to_vec());
    assert_eq!(theme[0].values[0].to_string(), "light");
}

#[test]
fn what_goes_wrong_is_said_for_a_moment() {
    let mut shot = Shot::with_design(&[rect("one00000", 0.0, 0.0, 50.0, 50.0)]);
    assert_eq!(message(&mut shot), None);
    shot.with(|shell, _, cx| {
        shell.update(cx, |shell, cx| shell.say("Copied.", false, cx));
    });
    assert_eq!(message(&mut shot).as_deref(), Some("Copied."));
    shot.cx.advance_clock(READ);
    shot.settle();
    assert_eq!(message(&mut shot), None);
    // Something to do about it takes longer to decide.
    shot.with(|shell, _, cx| {
        let offer = Offer::new("Undo", |_, _| {});
        shell.update(cx, |shell, cx| shell.say_with("Gone.".into(), offer, cx));
    });
    shot.cx.advance_clock(READ);
    shot.settle();
    assert_eq!(message(&mut shot).as_deref(), Some("Gone."));
    shot.cx.advance_clock(DECIDE.saturating_sub(READ));
    shot.settle();
    assert_eq!(message(&mut shot), None);
}

#[test]
fn the_foot_says_whether_everything_is_safe() {
    let mut shot = Shot::blind();
    let design = shot.open("home.zob", &[rect("one00000", 0.0, 0.0, 50.0, 50.0)]);
    shot.pick(&["one00000"]);
    shot.press("right");
    assert!(!design.is_saved());
    shot.press("cmd-s");
    // The writing is done beside the window.
    let until = std::time::Instant::now() + Duration::from_secs(5);
    while !design.is_saved() && std::time::Instant::now() < until {
        shot.settle();
    }
    assert!(design.is_saved());
    let text = std::fs::read_to_string(shot.room.folder.join("home.zob")).unwrap();
    assert!(
        text.contains("\"x\": 1") || text.contains("\"x\":1"),
        "{text}"
    );
    // A file that has gone is trouble.
    std::fs::remove_file(shot.room.folder.join("home.zob")).unwrap();
    shot.press("right");
    drop(design.save());
    shot.with(|shell, window, cx| {
        shell.update(cx, |shell, cx| {
            shell.hear(&Event::Trouble(design.clone()), window, cx);
        });
    });
    let said = message(&mut shot);
    let has_trouble = !design.troubles().is_empty();
    assert_eq!(said.is_some(), has_trouble, "{said:?}");
}

#[test]
fn panels_go_and_come_back() {
    let mut shot = Shot::with_design(&[rect("one00000", 0.0, 0.0, 50.0, 50.0)]);
    assert!(shot.has("add/page"));
    shot.press("cmd-\\");
    assert!(!shot.has("add/page"));
    // Looking for a layer needs them.
    shot.press("cmd-f");
    assert!(shot.has("add/page"));
}

#[test]
fn the_menu_of_the_canvas_is_about_what_is_there() {
    let mut shot = Shot::with_design(&[rect("one00000", 0.0, 0.0, 50.0, 50.0)]);
    shot.pick(&["one00000"]);
    let at = shot.with(|shell, _, cx| shell.read(cx).canvas().read(cx).bounds().center());
    shot.with(|shell, _, cx| {
        let canvas = shell.read(cx).canvas().clone();
        canvas.update(cx, |_, cx| cx.emit(canvas::Wish::Menu(at)));
    });
    shot.choose("Hide");
    assert_eq!(shot.keys("one00000")["hidden"], serde_json::json!(true));
    assert!(shot.says("Show"), "the eye of its row");
}
