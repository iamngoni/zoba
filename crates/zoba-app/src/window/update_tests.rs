//
//  Zoba
//  update_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use gpui_kit::TestAppContext;
use zoba_update::{Stuck, testing::Stage};

use super::*;
use crate::{
    look::Wanted,
    shots::{Shot, asked, dueo},
    testing::Room,
    updates::{Kept, begin},
};

/// A window, and a place that publishes newer ones.
fn stage(shot: &mut Shot) -> Stage {
    let stage = Stage::new(&shot.room.folder.join("stage"));
    let kept = shot.room.folder.join("settings.json");
    shot.with(|_, _, cx| settings::open(kept, cx));
    stage
}

/// Starts to look there.
fn look(shot: &mut Shot, updates: zoba_update::Updates) {
    let desk = shot.room.desk.clone();
    shot.with(|_, _, cx| begin(&desk, move || updates, cx));
}

fn kept(shot: &mut Shot) -> Kept {
    shot.with(|_, _, cx| settings::of(cx).updates)
}

#[test]
fn a_sign_says_that_a_newer_one_is_ready() {
    let mut shot = Shot::with_design(&[]);
    let stage = stage(&mut shot);
    assert!(!shot.has("update/sign"));
    stage.publish("90.0.0", "the new one");
    look(&mut shot, stage.updates());
    assert_eq!(shot.label("update/sign"), "Update ready");
    let sign = shot.place("update/sign");
    shot.click("update/sign");
    assert_eq!(shot.label("update/title"), "Zoba 90.0.0 is ready");
    // The card is right under it.
    let close = shot.place("update/close");
    assert!(close.top() > sign.bottom());
    assert!(close.right() < sign.right() && close.left() > sign.left());
    // It goes when somebody goes on working, and the sign stays.
    shot.press("escape");
    assert!(!shot.has("update/title"));
    shot.click("update/sign");
    shot.click("update/restart");
    assert_eq!(stage.installed(), "the new one");
    assert_eq!(shot.label("update/sign"), "Updating");
    assert_eq!(shot.label("update/title"), "Zoba 90.0.0 is going in");
    assert!(!shot.has("update/restart"));
}

#[test]
fn the_menu_shows_what_comes_of_it() {
    let mut shot = Shot::blind();
    let stage = stage(&mut shot);
    let desk = shot.room.desk.clone();
    let updates = stage.updates();
    shot.with(|_, _, cx| {
        updates::decide(When::Asked, cx);
        begin(&desk, move || updates, cx);
    });
    let check = |shot: &mut Shot| {
        shot.with(|_, window, cx| {
            window.dispatch_action(Box::new(crate::keys::CheckForUpdates), cx);
        });
    };
    // Nothing was ever published there.
    check(&mut shot);
    assert_eq!(
        shot.label("update/title"),
        "Zoba can't tell whether there is a newer one"
    );
    assert_eq!(shot.label("update/about"), "GitHub answered with 404.");
    // This one is the newest.
    let own = Version::OWN.to_string();
    stage.publish(&own, "the old one");
    shot.click("update/again");
    assert_eq!(
        shot.label("update/title"),
        format!("Zoba {own} is the newest")
    );
    assert!(shot.has("update/news") && !shot.has("update/restart"));
    // Asking once more leaves the card where it is.
    stage.publish("90.0.0", "the new one");
    check(&mut shot);
    assert_eq!(shot.label("update/title"), "Zoba 90.0.0 is ready");
    shot.click("update/close");
    assert!(!shot.has("update/title"));
    assert!(shot.has("update/sign"));
}

#[test]
fn one_that_somebody_has_to_get_is_told_of_once() {
    let mut shot = Shot::blind();
    let stage = stage(&mut shot);
    stage.publish("90.0.0", "the new one");
    look(&mut shot, stage.stuck(Stuck::NotMoved));
    assert_eq!(shot.label("update/sign"), "Zoba 90.0.0 is out");
    shot.click("update/sign");
    assert_eq!(
        shot.label("update/about"),
        "It can't go in by itself. Zoba runs from where it was downloaded. Move it to the \
         Applications folder."
    );
    assert!(shot.has("update/get"));
    // The sign stays as long as the card hangs under it.
    assert!(shot.has("update/sign"));
    assert_eq!(kept(&mut shot).told, None);
    shot.press("escape");
    assert!(!shot.has("update/sign"));
    assert_eq!(kept(&mut shot).told.as_deref(), Some("90.0.0"));
}

#[test]
fn the_settings_say_when_zoba_looks() {
    let mut shot = Shot::blind();
    let stage = stage(&mut shot);
    let own = Version::OWN.to_string();
    stage.publish(&own, "the old one");
    look(&mut shot, stage.updates());
    shot.press("cmd-,");
    assert!(shot.says("By itself") && shot.says("Only when I ask"));
    shot.click("updates/Only when I ask");
    assert_eq!(kept(&mut shot).when, When::Asked);
    stage.publish("90.0.0", "the new one");
    shot.click("updates/check");
    // The answer takes the place of the settings.
    assert_eq!(shot.label("update/title"), "Zoba 90.0.0 is ready");
    assert!(!shot.has("updates/check"));
    shot.press("escape");
    assert!(!shot.has("update/title") && !shot.has("updates/check"));
    let said = shot.with(|_, _, cx| line(cx));
    let known = format!("This is Zoba {own}. Zoba 90.0.0 is ready.");
    let when = "Zoba looks for a newer one when you ask it to.";
    assert_eq!(said, format!("{known} {when}"));
    shot.with(|_, _, cx| updates::decide(When::ByItself, cx));
    let said = shot.with(|_, _, cx| line(cx));
    let when = "Zoba looks once a day, and a newer one goes in when you quit.";
    assert_eq!(said, format!("{known} {when}"));
    // One that somebody built has nothing to choose.
    look(&mut shot, stage.stuck(Stuck::OwnBuild));
    shot.press("cmd-,");
    assert!(!shot.has("updates/By itself"));
    assert!(shot.has("updates/check"));
}

#[test]
fn nobody_has_to_wait_beside_one_that_arrives() {
    let mut shot = Shot::blind();
    let stage = stage(&mut shot);
    look(&mut shot, stage.updates());
    let next = Version::read("90.0.0").unwrap();
    shot.with(|shell, window, cx| {
        updates::pretend(Known::Arriving(next, 45), cx);
        shell.update(cx, |shell, cx| shell.open_update(Place::Middle, window, cx));
    });
    assert_eq!(shot.label("update/share"), "45%");
    shot.click("update/on");
    assert!(!shot.has("update/title"));
}

#[test]
fn everything_that_is_known_has_words() {
    let next = Version::read("90.0.0").unwrap();
    let why = || "there isn't enough room on the disk".to_owned();
    let all = [
        Known::Nothing,
        Known::Looking,
        Known::Newest,
        Known::Arriving(next, 40),
        Known::Ready(next),
        Known::ByHand(next, why()),
        Known::Coming(next),
        Known::Unknown(why()),
        Known::Failed(next, why()),
    ];
    for known in all {
        let (title, about) = words(&known);
        assert!(!title.is_empty() && !title.ends_with('.'), "{title}");
        let ends = about.is_empty() || about.ends_with('.');
        assert!(ends, "{about}");
        let version = match known {
            Known::Unknown(_) => continue,
            Known::Nothing | Known::Looking | Known::Newest => Version::OWN,
            _ => next,
        };
        assert!(
            format!("{title} {about}").contains(&version.to_string()),
            "{title}"
        );
    }
    assert_eq!(said("Is it online?"), "Is it online?");
    assert_eq!(said("no room"), "No room.");
}

#[gpui_kit::test]
fn zoba_says_once_that_it_is_a_newer_one(cx: &mut TestAppContext) {
    let room = Room::new();
    let (shell, mut cx) = asked(&room, cx);
    let own = Version::OWN.to_string();
    for (before, says) in [
        (None, false),
        (Some("0.0.1"), true),
        (Some(own.as_str()), false),
        (Some("90.0.0"), false),
    ] {
        cx.update(|_, cx| {
            settings::change(cx, |kept| kept.updates.ran = before.map(str::to_owned));
        });
        // Nobody sees it at first.
        let has_news = |is_seen| {
            move |_: &mut Window, cx: &mut App| updates::is_newer_than_before(is_seen, cx)
        };
        assert!(!cx.update(has_news(false)));
        assert_eq!(cx.update(has_news(true)), says);
        assert!(!cx.update(has_news(true)));
        let ran = cx.update(|_, cx| settings::of(cx).updates.ran);
        assert_eq!(ran.as_ref(), Some(&own));
    }
    cx.update(|_, cx| shell.update(cx, Shell::say_what_is_new));
    cx.run_until_parked();
    let offer = shell.read_with(&cx, |shell, _| {
        let message = shell.message.as_ref().unwrap();
        assert_eq!(message.words, format!("This is Zoba {own} now."));
        std::rc::Rc::clone(&message.offer.as_ref().unwrap().does)
    });
    cx.update(|window, cx| offer(window, cx));
    let opened = cx.opened_url().unwrap();
    assert!(
        opened.ends_with(&format!("/releases/tag/v{own}")),
        "{opened}"
    );
}

#[test]
fn it_looks_as_it_should() {
    for (wanted, name) in [(Wanted::Dark, "dark"), (Wanted::Light, "light")] {
        let mut shot = Shot::new(wanted, (1280.0, 800.0));
        let stage = stage(&mut shot);
        shot.open("dueo-mobile.zob", &dueo());
        stage.publish(&Version::OWN.to_string(), "the old one");
        look(&mut shot, stage.updates());
        for (at, known) in [
            Known::Looking,
            Known::Newest,
            Known::Arriving(Version::read("0.3.0").unwrap(), 45),
            Known::Ready(Version::read("0.3.0").unwrap()),
            Known::ByHand(Version::read("0.3.0").unwrap(), Stuck::NotMoved.to_string()),
            Known::Unknown("GitHub can't be reached. Is this computer online?".to_owned()),
        ]
        .into_iter()
        .enumerate()
        {
            shot.with(|_, _, cx| updates::pretend(known, cx));
            if shot.has("update/sign") {
                shot.take(&format!("update-{name}-{at}-sign"));
                shot.click("update/sign");
            } else {
                shot.with(|shell, window, cx| {
                    shell.update(cx, |shell, cx| {
                        shell.open_update(Place::Middle, window, cx);
                    });
                });
            }
            shot.take(&format!("update-{name}-{at}"));
            shot.press("escape");
        }
        shot.with(|_, _, cx| updates::pretend(Known::Newest, cx));
        shot.press("cmd-,");
        shot.take(&format!("update-{name}-settings"));
    }
}
