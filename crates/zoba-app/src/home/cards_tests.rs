//
//  Zoba
//  cards_tests.rs
//
//  Created by Ngonidzashe Mangudya on 26/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use super::{super::tests::after_work, *};
use crate::{look::Wanted, shots::Shot, testing::spot};

/// Does something with the start screen itself.
fn with_home<T>(shot: &mut Shot, work: impl FnOnce(&mut Home, &mut Context<Home>) -> T) -> T {
    shot.with(|shell, _, cx| {
        let home = shell.read(cx).home.clone();
        home.update(cx, work)
    })
}

/// Whether somebody types a name on a card.
fn is_naming(shot: &mut Shot) -> bool {
    with_home(shot, |home, cx| home.typist.read(cx).id().is_some())
}

#[test]
fn a_right_click_shows_what_can_be_done() {
    for (wanted, name) in [
        (Wanted::Dark, "home-menu-dark"),
        (Wanted::Light, "home-menu-light"),
    ] {
        let mut shot = Shot::new(wanted, (1440.0, 900.0));
        after_work(&mut shot);
        let before = shot.cards();
        let card = shot.card("site.zob");
        shot.click_right(card);
        shot.take(name);
        assert_eq!(
            shot.offers(),
            [
                "Open",
                "Rename",
                "Duplicate",
                keys::SHOW_FILE,
                "Copy path",
                "Remove from this list",
                keys::THROW_AWAY,
            ]
        );
        // Nothing happens when somebody only looks.
        shot.press("escape");
        assert_eq!(shot.offers(), Vec::<String>::new());
        assert_eq!(shot.cards(), before);
        assert!(!shot.has("tab/0"));
    }
}

#[test]
fn a_menu_goes_to_the_design_that_is_pressed_next() {
    let mut shot = Shot::at_home(&["bills.zob", "rent.zob"]);
    let (bills, rent) = (shot.card("bills.zob"), shot.card("rent.zob"));
    shot.click_right(bills.clone());
    shot.click_right(rent.clone());
    shot.choose("Open");
    assert_eq!(shot.label("tab/0"), "rent.zob");
    // A click beside it only closes it.
    shot.click("tab/home");
    shot.click_right(bills);
    shot.click(rent.clone());
    assert_eq!(shot.offers(), Vec::<String>::new());
    assert!(shot.has("home/new"), "the start screen is still there");
    shot.click(rent);
    assert!(!shot.has("home/new"));
}

#[test]
fn a_name_is_typed_on_the_card() {
    for (wanted, name) in [
        (Wanted::Dark, "home-rename-dark"),
        (Wanted::Light, "home-rename-light"),
    ] {
        let mut shot = Shot::new(wanted, (1440.0, 900.0));
        after_work(&mut shot);
        shot.choose_for("site.zob", "Rename");
        assert!(is_naming(&mut shot));
        shot.take(name);
        // All of it is selected, so that is what goes.
        shot.write("Landing page");
        shot.press("enter");
        assert!(!is_naming(&mut shot));
        assert!(shot.cards().contains(&"Landing page.zob".to_owned()));
        assert!(!shot.cards().contains(&"site.zob".to_owned()));
        assert!(shot.room.folder.join("Landing page.zob").is_file());
        assert!(!shot.room.folder.join("site.zob").exists());
        // It keeps its picture.
        assert_eq!(with_home(&mut shot, |home, _| home.covers()), 2);
        assert_eq!(shot.message(), None);
        // The window has the keyboard again.
        shot.press("cmd-n");
        assert!(shot.has("tab/0"));
    }
}

#[test]
fn a_name_can_stay_what_it_is() {
    let mut shot = Shot::at_home(&["bills.zob"]);
    for keys in ["escape", "enter", "cmd-a backspace enter"] {
        shot.choose_for("bills.zob", "Rename");
        if keys == "escape" {
            shot.write("something else");
        }
        shot.press(keys);
        assert!(!is_naming(&mut shot), "{keys}");
        assert_eq!(shot.cards(), ["bills.zob"], "{keys}");
        assert_eq!(shot.message(), None, "{keys}");
        assert!(shot.room.folder.join("bills.zob").is_file(), "{keys}");
    }
}

#[test]
fn a_click_elsewhere_takes_the_name_and_does_nothing_else() {
    let mut shot = Shot::at_home(&["bills.zob", "rent.zob"]);
    shot.come_to_front();
    let rent = shot.card("rent.zob");
    shot.choose_for("bills.zob", "Rename");
    shot.write("food");
    shot.click(rent.clone());
    assert!(!is_naming(&mut shot));
    assert_eq!(shot.cards(), ["rent.zob", "food.zob"]);
    assert!(!shot.has("tab/0"), "that click was only for the name");
    // A click into the field itself is about what is typed there.
    shot.choose_for("food.zob", "Rename");
    let food = shot.card("food.zob");
    let card = shot.place(food);
    shot.click_at(card.bottom_left() + spot(30.0, -36.0));
    assert!(is_naming(&mut shot) && !shot.has("tab/0"));
    shot.click_at(spot(1200.0, 850.0));
    assert!(!is_naming(&mut shot));
    shot.click(rent);
    assert_eq!(shot.label("tab/0"), "rent.zob");
}

#[test]
fn a_menu_finds_a_file_that_was_renamed_under_it() {
    let mut shot = Shot::at_home(&["bills.zob"]);
    shot.room.clock.advance(60_000);
    let bills = shot.card("bills.zob");
    shot.click_right(bills);
    let path = shot.room.folder.join("bills.zob");
    with_home(&mut shot, |_, cx| {
        cx.emit(Wish::Rename(path.clone(), "rent".into()));
    });
    shot.choose("Duplicate");
    assert_eq!(shot.cards(), ["rent copy.zob", "rent.zob"]);
    assert!(!path.exists());
}

#[test]
fn the_name_on_a_card_has_its_ending_only_once() {
    let mut shot = Shot::at_home(&["bills.zob"]);
    shot.choose_for("bills.zob", "Rename");
    shot.write("rent.zob");
    shot.press("enter");
    assert_eq!(shot.cards(), ["rent.zob"]);
    assert!(shot.room.folder.join("rent.zob").is_file());
}
