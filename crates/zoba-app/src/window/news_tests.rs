//
//  Zoba
//  news_tests.rs
//
//  Created by Ngonidzashe Mangudya on 29/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use zoba_update::{own_news, testing::Stage};

use super::*;
use crate::{
    keys::WhatsNew,
    look::Wanted,
    settings,
    shots::Shot,
    updates::{begin, pretend},
};

fn own() -> String {
    format!("news/{}", Version::OWN)
}

fn ask(shot: &mut Shot) {
    shot.with(|_, window, cx| window.dispatch_action(Box::new(WhatsNew), cx));
}

/// Finds a newer one that says this about itself.
fn publish(shot: &mut Shot, news: Option<&str>) -> Stage {
    let stage = Stage::new(&shot.room.folder.join("stage"));
    match news {
        Some(news) => stage.publish_with_news("90.0.0", "the new one", news),
        None => stage.publish("90.0.0", "the new one"),
    }
    let kept = shot.room.folder.join("settings.json");
    let (desk, updates) = (shot.room.desk.clone(), stage.updates());
    shot.with(|_, _, cx| {
        settings::open(kept, cx);
        begin(&desk, move || updates, cx);
    });
    stage
}

/// What a later version could say, with this one after it.
fn later() -> String {
    format!(
        r#"[{{"version": "90.0.0", "date": "2027-02-03", "about": "Zoba can fly.",
              "new": [{{"title": "Wings", "words": "They are in the View menu."}}]}},
            {{"version": "{}", "date": "someday", "about": "It could walk."}}]"#,
        Version::OWN
    )
}

#[test]
fn it_shows_what_is_new_without_any_other_program() {
    for (wanted, name) in [(Wanted::Dark, "news-dark"), (Wanted::Light, "news-light")] {
        let mut shot = Shot::new(wanted, (1280.0, 860.0));
        ask(&mut shot);
        shot.take(name);
        assert_eq!(shot.label(own()), format!("Zoba {}", Version::OWN));
        // All versions are there, the newest at the top.
        let places: Vec<_> = own_news()
            .iter()
            .map(|own| shot.place(format!("news/{}", own.version)).top())
            .collect();
        assert!(places.is_sorted(), "{places:?}");
        assert!(!shot.has("news/restart"), "it is in already");
        // Asking once more leaves it there.
        ask(&mut shot);
        assert!(shot.has(own()));
        shot.press("escape");
        assert!(!shot.has(own()));
        ask(&mut shot);
        shot.click("news/close");
        assert!(!shot.has(own()));
    }
}

#[test]
fn it_fits_in_a_small_window() {
    let mut shot = Shot::new(Wanted::Light, (900.0, 420.0));
    ask(&mut shot);
    shot.take("news-small");
    let card = shot.place("float/news");
    assert!(
        card.top() >= px(0.0) && card.bottom() <= px(420.0),
        "{card:?}"
    );
}

#[test]
fn a_newer_one_is_read_about_before_it_goes_in() {
    for (wanted, name) in [
        (Wanted::Dark, "news-ready-dark"),
        (Wanted::Light, "news-ready-light"),
    ] {
        let mut shot = Shot::new(wanted, (1280.0, 860.0));
        let stage = publish(&mut shot, Some(&later()));
        shot.click("update/sign");
        shot.click("update/news");
        assert!(!shot.has("update/title"), "it takes the place of the card");
        shot.take(name);
        assert_eq!(shot.label("news/90.0.0"), "Zoba 90.0.0");
        assert!(shot.has(own()));
        shot.click("news/restart");
        assert_eq!(stage.installed(), "the new one");
    }
}

#[test]
fn one_that_says_nothing_has_nothing_to_show() {
    let mut shot = Shot::blind();
    let _stage = publish(&mut shot, None);
    shot.click("update/sign");
    assert_eq!(shot.label("update/title"), "Zoba 90.0.0 is ready");
    assert!(!shot.has("update/news"));
    // This one still knows about itself.
    shot.press("escape");
    ask(&mut shot);
    assert!(shot.has(own()) && !shot.has("news/90.0.0"));
}

#[test]
fn one_that_was_withdrawn_is_not_spoken_of() {
    let mut shot = Shot::blind();
    let _stage = publish(&mut shot, Some(&later()));
    shot.with(|_, _, cx| pretend(Known::Newest, cx));
    ask(&mut shot);
    assert!(shot.has(own()) && !shot.has("news/90.0.0"));
}

#[test]
fn the_settings_and_the_card_lead_there() {
    let mut shot = Shot::blind();
    shot.press("cmd-,");
    shot.click("updates/news");
    assert!(shot.has(own()) && !shot.has("updates/check"));
    shot.press("escape");
    assert!(!shot.has(own()) && !shot.has("updates/check"));
}

#[test]
fn a_day_is_said_in_words() {
    assert_eq!(day("2026-12-09").as_deref(), Some("9 December 2026"));
    assert_eq!(day("soon"), None);
}
