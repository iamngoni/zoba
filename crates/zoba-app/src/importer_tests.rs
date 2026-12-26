//
//  Zoba
//  importer_tests.rs
//
//  Created by Ngonidzashe Mangudya on 26/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use proptest::prelude::*;
use zoba_file::testing::config;

use super::*;
use crate::{
    keys::ImportPage,
    look::Wanted,
    shots::{Shot, dueo},
};

/// Opens the card the way the menus do.
fn open(shot: &mut Shot) {
    shot.with(|_, window, cx| window.dispatch_action(Box::new(ImportPage), cx));
    shot.settle();
}

fn is_on(shot: &mut Shot, name: &'static str) -> bool {
    shot.find(name).checked() == Some(true)
}

/// Keeps settings, which other tests do without.
fn keep(shot: &mut Shot) {
    let path = shot.room.folder.join("settings.json");
    shot.with(|_, _, cx| settings::open(path, cx));
}

#[test]
fn the_card_shows_what_there_is_to_choose() {
    for (wanted, name) in [
        (Wanted::Dark, "import-dark"),
        (Wanted::Light, "import-light"),
    ] {
        let mut shot = Shot::new(wanted, (1280.0, 800.0));
        shot.open("dueo-mobile.zob", &dueo());
        open(&mut shot);
        shot.write("stripe.com/pricing");
        shot.click("import/Phone");
        shot.take(name);
        assert!(is_on(&mut shot, "import/Desktop") && is_on(&mut shot, "import/Phone"));
        assert!(!is_on(&mut shot, "import/Tablet") && !is_on(&mut shot, "import/dark"));
    }
}

#[test]
fn it_is_asked_for_from_everywhere() {
    let mut shot = Shot::blind();
    shot.settle();
    shot.click("home/page");
    assert!(shot.has("import/title"));
    shot.press("escape");
    assert!(!shot.has("import/title"));
    shot.click("home/page");
    shot.click("import/close");
    assert!(!shot.has("import/title"));
    // And with words for it that somebody may think of.
    shot.press("cmd-k");
    shot.write("website");
    shot.press("enter");
    shot.settle();
    assert!(shot.has("import/title"));
}

#[test]
fn only_what_may_be_a_page_is_asked_for() {
    let mut shot = Shot::blind();
    keep(&mut shot);
    open(&mut shot);
    // Nothing is there yet.
    shot.take("import-empty");
    assert_eq!(shot.find("import/go").disabled(), Some(true));
    shot.press("enter");
    shot.click("import/go");
    assert!(shot.has("import/title") && !shot.has("import/why"));
    // The button knows what is missing, and that is where one writes next.
    shot.write("the bills");
    shot.settle();
    assert_eq!(shot.find("import/go").disabled(), None);
    shot.press("enter");
    assert_eq!(
        shot.label("import/why"),
        "That isn't the address of a page."
    );
    shot.take("import-why");
    // That is over as soon as somebody writes something else.
    shot.write("s");
    assert!(!shot.has("import/why"));
    // Without a screen there is nothing to see it on.
    shot.press("cmd-a");
    shot.write("localhost:1");
    shot.click("import/Desktop");
    assert!(!shot.has("import/why"));
    shot.click("import/go");
    assert_eq!(shot.label("import/why"), "Choose at least one size.");
    shot.take("import-none");
    shot.press("enter");
    assert!(shot.has("import/title"));
    let kept = |shot: &mut Shot| shot.with(|_, _, cx| settings::of(cx).pages);
    assert_eq!(kept(&mut shot), Choice::default());
    // What somebody wants is what they get to choose from the next time.
    shot.click("import/Tablet");
    assert!(!shot.has("import/why"));
    shot.click("import/dark");
    shot.click("import/go");
    assert!(!shot.has("import/title"));
    let own = Choice {
        on: vec![On::Tablet],
        is_dark: true,
    };
    assert_eq!(kept(&mut shot), own);
    open(&mut shot);
    assert!(is_on(&mut shot, "import/Tablet") && is_on(&mut shot, "import/dark"));
    assert!(!is_on(&mut shot, "import/Desktop"));
}

#[test]
fn the_keyboard_gets_everywhere() {
    let mut shot = Shot::blind();
    open(&mut shot);
    shot.write("localhost:1");
    shot.press("tab tab space");
    assert!(is_on(&mut shot, "import/Tablet"));
    shot.press("shift-tab space");
    assert!(!is_on(&mut shot, "import/Desktop"));
    shot.press("tab tab tab space");
    assert!(is_on(&mut shot, "import/dark"));
    // After the last one it begins again.
    shot.press("tab tab");
    shot.write("0");
    for (keys, name) in [
        ("shift-tab", "import-focus"),
        ("shift-tab", "import-focus-dark"),
        ("shift-tab", "import-focus-phone"),
        ("tab tab", "import-focus-again"),
    ] {
        shot.press(keys);
        shot.take(name);
    }
    shot.press("space");
    assert!(!shot.has("import/title"));
}

#[test]
fn a_button_that_does_nothing_isnt_stopped_at() {
    let mut shot = Shot::blind();
    open(&mut shot);
    // From the last screen to the switch, and then to the field again.
    for _ in 0..STOPS - 1 {
        shot.press("tab");
    }
    shot.write("a.dev");
    assert_eq!(shot.value("import/address"), "a.dev");
    shot.press("shift-tab");
    shot.write("b");
    assert_eq!(shot.value("import/address"), "a.dev");
}

#[test]
fn enter_asks_for_the_page_from_everywhere() {
    for tabs in 0..STOPS {
        let mut shot = Shot::blind();
        keep(&mut shot);
        open(&mut shot);
        shot.write("localhost:1");
        for _ in 0..tabs {
            shot.press("tab");
        }
        shot.press("enter");
        assert!(!shot.has("import/title"), "after {tabs} tabs");
        // And nothing else happens to what somebody is at.
        let kept = shot.with(|_, _, cx| settings::of(cx).pages);
        assert_eq!(kept, Choice::default(), "after {tabs} tabs");
    }
}

#[test]
fn whoever_cant_see_it_hears_what_it_is() {
    let mut shot = Shot::blind();
    open(&mut shot);
    let card = shot.find("float/import");
    assert_eq!(card.role(), Some(Role::Dialog));
    assert_eq!(card.label(), Some("Import a web page"));
    assert_eq!(shot.label("import/Tablet"), "Tablet, 834 wide");
    assert_eq!(shot.label("import/dark"), "Its dark version, if it has one");
}

#[test]
fn without_a_browser_it_says_what_is_missing() {
    let mut shot = Shot::blind();
    let folder = shot.room.folder.clone();
    shot.with(|shell, window, cx| {
        let view = cx.new(|cx| Importer::new(String::new(), folder, false, window, cx));
        let floats = shell.read(cx).floats().clone();
        floats.update(cx, |floats, cx| {
            floats.show("import", crate::ui::floats::Place::Top, &view, window, cx);
        });
    });
    shot.take("import-nobody");
    assert!(shot.label("import/why").contains("Chrome"));
    assert!(!shot.has("import/go") && !shot.has("import/Phone"));
    // There is nowhere to go on the card, but it can be left.
    shot.press("tab enter shift-tab");
    assert!(shot.has("import/title"));
    shot.press("escape");
    assert!(!shot.has("import/title"));
}

proptest! {
    #![proptest_config(config(64))]

    /// Whatever somebody presses, the screens stay in their order, and a
    /// second press takes back the first.
    #[test]
    fn screens_stay_in_order(presses in proptest::collection::vec(0..3_usize, 0..9)) {
        let mut own = Choice::default();
        for at in &presses {
            own.turn(On::ALL[*at]);
        }
        let mut order: Vec<_> = On::ALL.into_iter().filter(|on| own.on.contains(on)).collect();
        prop_assert_eq!(&own.on, &order);
        order.dedup();
        prop_assert_eq!(&own.on, &order);
        for at in presses.iter().rev() {
            own.turn(On::ALL[*at]);
        }
        prop_assert_eq!(own, Choice::default());
    }
}
