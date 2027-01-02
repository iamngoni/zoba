//
//  Zoba
//  history_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use serde_json::json;
use zoba_doc::testing::{PAGE, path};
use zoba_engine::{Design, Edit};

use super::*;
use crate::{
    look::Wanted as Colours,
    shots::{Shot, dueo},
    testing::{claude, codex, did, edit, rect},
};

const HOUR: i64 = 3_600_000;
const DAY: i64 = 24 * HOUR;

fn is_open(shot: &mut Shot) -> bool {
    shot.with(|shell, _, cx| shell.read(cx).floats().read(cx).has("history"))
}

/// The names of the lines there are, from the top.
fn seen(shot: &mut Shot) -> Vec<String> {
    let mut all = Vec::new();
    for at in 0..30_usize {
        if !shot.has(("change", at)) {
            break;
        }
        all.push(shot.label(("change", at)));
    }
    all
}

/// The line that is looked at.
fn at(shot: &mut Shot) -> String {
    let lines = seen(shot);
    let mut lines = lines.into_iter().enumerate();
    let own = lines.find(|(at, _)| shot.find(("change", *at)).selected() == Some(true));
    own.map_or_default(|(_, name)| name)
}

/// Lets the window know what was done from outside.
fn catch_up(shot: &mut Shot) {
    let board = shot.board();
    shot.with(|_, _, cx| board.update(cx, Board::catch_up));
}

/// A design that people and agents have worked on for some days.
fn worked_on(shot: &mut Shot) -> Design {
    let design = shot.open("dueo.zob", &dueo());
    let clock = shot.room.clock.clone();
    let user = Author::User;
    clock.advance(HOUR);
    did(
        &design,
        &claude(),
        "Named the page of bills",
        "billsh00",
        &json!({"text": "All bills"}),
    );
    clock.advance(2 * DAY);
    did(
        &design,
        &user,
        "Changed the colour of Due this month",
        "homeduem",
        &json!({"fill": "#1B4B8F"}),
    );
    design
        .name_version(&user, "Before the new home screen")
        .unwrap();
    clock.advance(20 * 60_000);
    did(
        &design,
        &codex(),
        "Made the bar thicker",
        "homebar0",
        &json!({"h": 10}),
    );
    clock.advance(DAY);
    did(
        &design,
        &claude(),
        "Moved Bills beside Home",
        "bills123",
        &json!({"x": 440}),
    );
    clock.advance(25 * 60_000);
    edit(&design, &claude(), |draft| {
        draft.remove(&path("billsfnd"), zoba_doc::Users::Refuse)?;
        draft.update(
            &path("billsh00"),
            &zoba_doc::testing::map(&json!({"text": "Your bills"})),
        )
    });
    clock.advance(7 * 60_000);
    did(
        &design,
        &user,
        "Changed the words of Hello",
        "homehi00",
        &json!({"text": "Hello, Tariro"}),
    );
    catch_up(shot);
    design
}

#[test]
fn it_looks_right() {
    for (wanted, name) in [(Colours::Dark, "dark"), (Colours::Light, "light")] {
        let mut shot = Shot::new(wanted, (1440.0, 900.0));
        worked_on(&mut shot);
        shot.click("history");
        shot.take(&format!("history-{name}"));
        shot.press("down");
        shot.take(&format!("history-removed-{name}"));
        shot.press("down");
        shot.take(&format!("history-moved-{name}"));
        shot.press("down down");
        shot.take(&format!("history-named-{name}"));
        shot.write("bar");
        shot.take(&format!("history-found-{name}"));
    }
}

#[test]
fn everything_that_was_done_is_listed() {
    let mut shot = Shot::blind();
    worked_on(&mut shot);
    shot.click("history");
    assert!(is_open(&mut shot));
    assert_eq!(
        seen(&mut shot),
        [
            "You: Changed the words of Hello",
            "Claude: Changed something",
            "Claude: Moved Bills beside Home",
            "Codex: Made the bar thicker",
            "You: Before the new home screen",
            "Claude: Named the page of bills",
            ": How it was at first",
        ]
    );
    for day in ["Today", "Yesterday", "Friday 15 January"] {
        assert!(shot.says(day), "{day}");
    }
    assert_eq!(shot.label("history/title"), "Changed the words of Hello");
    let about = shot.label("history/about");
    assert!(about.starts_with("You, "), "{about}");
    assert!(about.ends_with(", version 6"), "{about}");
    assert_eq!(shot.label("history/before"), "Before, 1 marked");
    assert_eq!(shot.label("history/after"), "After, 1 marked");
    // It is how the design is now, so there is nothing to go back to.
    assert!(!shot.has("history/go") && shot.has("history/take"));
    // Pressing the same again closes it.
    shot.press("escape");
    assert!(!is_open(&mut shot));
}

#[test]
fn one_goes_through_it_with_the_keys() {
    let mut shot = Shot::blind();
    worked_on(&mut shot);
    shot.click("history");
    shot.press("down down");
    assert_eq!(at(&mut shot), "Claude: Moved Bills beside Home");
    assert_eq!(shot.label("history/title"), "Moved Bills beside Home");
    assert!(shot.has("history/go"));
    // Enter doesn't do anything that somebody could regret.
    let before = shot.doc();
    shot.press("enter");
    assert!(is_open(&mut shot));
    assert_eq!(shot.doc(), before);
    shot.click(("change", 5_usize));
    assert_eq!(shot.label("history/title"), "Named the page of bills");
    // The first version there is has nothing before it.
    shot.press("down");
    assert_eq!(shot.label("history/title"), "How it was at first");
    assert!(shot.has("history/the page after it"));
    assert!(!shot.has("history/before") && !shot.has("history/take"));
    // It is found by who did it, and by its name.
    shot.write("codex");
    assert_eq!(seen(&mut shot), ["Codex: Made the bar thicker"]);
    assert_eq!(shot.label("history/title"), "Made the bar thicker");
    shot.press("cmd-a");
    shot.write("home screen");
    assert_eq!(seen(&mut shot), ["You: Before the new home screen"]);
    let about = shot.label("history/about");
    assert!(about.starts_with("You: Changed the colour of Due this month, "));
    shot.press("cmd-a");
    shot.write("zzz");
    assert!(shot.says("Nothing here is called that."));
    assert!(!shot.has("history/title"));
}

#[test]
fn one_goes_back_to_what_was() {
    let mut shot = Shot::blind();
    let design = worked_on(&mut shot);
    let first = design.version(2).unwrap();
    shot.click("history");
    shot.click(("change", 4_usize));
    shot.click("history/go");
    assert!(!is_open(&mut shot));
    let same = |one: &zoba_doc::Document, other: &zoba_doc::Document| {
        zoba_doc::Delta::between(one, other).is_empty()
    };
    assert!(same(&shot.doc(), &first));
    // One can take that back.
    shot.press("cmd-z");
    assert!(shot.doc().layer("homehi00".parse().unwrap()).is_some());
    assert!(!same(&shot.doc(), &first));
    shot.click("history");
    assert_eq!(
        seen(&mut shot)[..2],
        [
            "You: Took back “Went back to “Before the new home screen””",
            "You: Went back to “Before the new home screen”"
        ]
    );
    // The same with the keys.
    shot.press("down cmd-enter");
    assert!(!is_open(&mut shot));
    assert!(same(&shot.doc(), &first));
}

#[test]
fn one_change_is_taken_back_and_the_rest_stays() {
    let mut shot = Shot::blind();
    worked_on(&mut shot);
    shot.click("history");
    shot.click(("change", 3_usize));
    shot.click("history/take");
    assert!(!is_open(&mut shot));
    assert_eq!(shot.keys("homebar0")["h"], 6);
    assert_eq!(shot.keys("homehi00")["text"], "Hello, Tariro");
    assert!(shot.says(&format!(
        "Took back “Made the bar thicker”. {} undoes that.",
        crate::keys::shown("cmd-z")
    )));
    // There is nothing left of it now.
    shot.click("history");
    shot.click(("change", 4_usize));
    assert_eq!(shot.label("history/title"), "Made the bar thicker");
    shot.click("history/take");
    assert!(shot.says("Nothing is left of that to take back."));
    // And what somebody changed since isn't touched.
    shot.click("history");
    shot.click(("change", 6_usize));
    assert_eq!(shot.label("history/title"), "Named the page of bills");
    shot.click("history/take");
    assert!(shot.says("All of that was changed since, so it stays as it is."));
}

#[test]
fn a_version_gets_a_name_and_loses_it() {
    let mut shot = Shot::blind();
    let design = worked_on(&mut shot);
    shot.click("history");
    shot.click(("change", 2_usize));
    shot.click("history/name");
    shot.write("Side by side");
    shot.press("enter");
    assert!(is_open(&mut shot));
    assert_eq!(seen(&mut shot)[2], "Claude: Side by side");
    assert_eq!(at(&mut shot), "Claude: Side by side");
    let names = |design: &Design| -> Vec<(u64, String)> {
        let all = design.named_versions().into_iter();
        all.map(|own| (own.revision, own.name.to_string()))
            .collect()
    };
    assert_eq!(names(&design)[1], (4, "Side by side".to_owned()));
    shot.click("history/name");
    shot.press("cmd-a backspace enter");
    assert_eq!(seen(&mut shot)[2], "Claude: Moved Bills beside Home");
    assert_eq!(names(&design).len(), 1);
}

#[test]
fn an_old_version_opens_as_a_file_of_its_own() {
    let mut shot = Shot::blind();
    let design = worked_on(&mut shot);
    for name in [
        "dueo, Before the new home screen.zob",
        "dueo, Before the new home screen 2.zob",
    ] {
        shot.with(|shell, window, cx| {
            shell.update(cx, |shell, cx| shell.turn_to(0, window, cx));
        });
        shot.click("history");
        shot.click(("change", 4_usize));
        shot.click("history/copy");
        let board = shot.board();
        let (path, doc) = shot.with(|_, _, cx| {
            let board = board.read(cx);
            (board.design().path(), board.doc().clone())
        });
        assert_eq!(path, shot.room.folder.join(name));
        assert_eq!(doc.layer_count(), design.version(2).unwrap().layer_count());
    }
}

#[test]
fn what_others_do_meanwhile_comes_in() {
    let mut shot = Shot::blind();
    let design = worked_on(&mut shot);
    shot.click("history");
    shot.press("down");
    let own = at(&mut shot);
    did(
        &design,
        &claude(),
        "Moved Home",
        "home1234",
        &json!({"y": 40}),
    );
    catch_up(&mut shot);
    assert_eq!(seen(&mut shot)[0], "Claude: Moved Home");
    // Somebody goes on looking at the same change.
    assert_eq!(at(&mut shot), own);
    assert_eq!(seen(&mut shot).len(), 8);
}

#[test]
fn letters_of_a_word_are_one_change() {
    let mut shot = Shot::with_design(&[rect("one00000", 0.0, 0.0, 50.0, 50.0)]);
    let board = shot.board();
    let design = shot.with(|_, _, cx| board.read(cx).design().clone());
    for w in 51..56 {
        let from = design.now();
        let mut draft = zoba_doc::Draft::new(&from.doc);
        let keys = zoba_doc::testing::map(&json!({"w": w}));
        draft.update(&path("one00000"), &keys).unwrap();
        let edit = Edit {
            from,
            doc: draft.finish().0,
            what: "Made it wider".into(),
            group: Some("w".into()),
            part_of: None,
        };
        design.commit(&Author::User, &edit).unwrap();
    }
    catch_up(&mut shot);
    shot.click("history");
    assert_eq!(
        seen(&mut shot),
        ["You: Made it wider", ": How it was at first"]
    );
    shot.click("history/take");
    assert_eq!(shot.keys("one00000")["w"], 50);
}

#[test]
fn a_long_history_is_read_bit_by_bit() {
    let mut shot = Shot::with_design(&[rect("one00000", 0.0, 0.0, 50.0, 50.0)]);
    let board = shot.board();
    let design = shot.with(|_, _, cx| board.read(cx).design().clone());
    for x in 1..=700 {
        did(
            &design,
            &claude(),
            &format!("Step {x}"),
            "one00000",
            &json!({"x": x}),
        );
    }
    catch_up(&mut shot);
    shot.click("history");
    assert_eq!(seen(&mut shot)[0], "Claude: Step 700");
    // What was done at first is there too, once somebody looks for it.
    shot.write("step 12");
    let all = seen(&mut shot);
    assert_eq!(all.len(), 17);
    assert_eq!(
        (&*all[0], &*all[16]),
        ("Claude: Step 612", "Claude: Step 12")
    );
}

#[test]
fn pictures_are_as_big_as_there_is_room() {
    let room = (700.0, 500.0);
    // Two phones stand beside each other, and two wide screens over each other.
    let (phone, is_stacked) = pictures::fit((400.0, 800.0), room, 2);
    assert!(!is_stacked && (phone * 800.0 + f64::from(pictures::TITLE) - 500.0).abs() < 0.001);
    let (wide, is_stacked) = pictures::fit((1600.0, 400.0), room, 2);
    assert!(is_stacked && (wide * 1600.0 - 700.0).abs() < 0.001);
    // One has all of it, and small things don't get huge.
    let (one, is_stacked) = pictures::fit((1400.0, 400.0), room, 1);
    assert!(!is_stacked && (one - 0.5).abs() < 0.001);
    assert_eq!(pictures::fit((10.0, 10.0), room, 1), (3.0, false));
}

#[test]
fn the_page_it_was_on_is_named_when_there_are_several() {
    let mut shot = Shot::with_design(&[rect("one00000", 0.0, 0.0, 50.0, 50.0)]);
    let board = shot.board();
    let design = shot.with(|_, _, cx| board.read(cx).design().clone());
    edit(&design, &claude(), |draft| {
        let page = draft.add_page("Ideas", None);
        let new = rect("two00000", 0.0, 0.0, 50.0, 50.0);
        draft
            .insert_json(&page.into(), zoba_doc::At::End, &new)
            .map(drop)
    });
    catch_up(&mut shot);
    shot.click("history");
    assert!(shot.label("history/about").ends_with(", on Ideas"));
    // It is only there since this change.
    assert!(shot.has("history/the page after it") && !shot.has("history/before"));
    // Taking it back shows the page again that is left.
    shot.click("history/take");
    assert_eq!(shot.hand(|hand| hand.page()), PAGE.parse().unwrap());
    shot.click("history");
    assert!(shot.has("history/before") && !shot.has("history/after"));
}

#[test]
fn the_list_in_history_can_be_resized() {
    use gpui_kit::{Modifiers, point, px};

    let mut shot = Shot::blind();
    let path = shot.room.folder.join("settings.json");
    shot.with(|_, _, cx| settings::open(path.clone(), cx));
    worked_on(&mut shot);
    shot.click("history");
    let before = shot.place("split/history").center();
    shot.drag(
        before,
        before + point(px(90.0), px(0.0)),
        Modifiers::default(),
    );
    let after = shot.place("split/history").center();
    assert!((f32::from(after.x - before.x) - 90.0).abs() < 1.5);
    assert!(
        shot.with(|_, _, cx| settings::of(cx).panels.history)
            .is_some()
    );
    // Double-click restores the usual width.
    shot.click_twice("split/history");
    let reset = shot.place("split/history").center();
    assert!((f32::from(reset.x - before.x)).abs() < 1.5);
    assert_eq!(shot.with(|_, _, cx| settings::of(cx).panels.history), None);
}
