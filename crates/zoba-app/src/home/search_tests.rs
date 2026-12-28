//
//  Zoba
//  search_tests.rs
//
//  Created by Ngonidzashe Mangudya on 29/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use proptest::prelude::*;
use zoba_file::testing::config;

use super::{super::tests::after_work, *};
use crate::{look::Wanted as Wear, shots::Shot, testing::rect};

fn known(path: &str) -> Known {
    Known {
        path: path.into(),
        name: "one".into(),
        opened: 0,
        is_left_out: false,
    }
}

/// Does something with the start screen itself.
fn with_home<T>(shot: &mut Shot, work: impl FnOnce(&mut Home, &mut Context<Home>) -> T) -> T {
    shot.with(|shell, _, cx| {
        let home = shell.read(cx).home.clone();
        home.update(cx, work)
    })
}

/// The card that ⏎ opens.
fn next(shot: &mut Shot) -> Option<String> {
    let all = shot.cards();
    let is_next = |at: &usize| shot.find(("recent", *at)).selected() == Some(true);
    let at = (0..all.len()).find(is_next)?;
    Some(all[at].clone())
}

#[test]
fn typing_leaves_what_fits() {
    for (wanted, name) in [
        (Wear::Dark, "home-find-dark"),
        (Wear::Light, "home-find-light"),
    ] {
        let mut shot = Shot::new(wanted, (1440.0, 900.0));
        after_work(&mut shot);
        let before = shot.cards();
        assert_eq!(next(&mut shot), None, "nobody looks for anything");
        shot.press("cmd-f");
        shot.write("DUEO");
        assert_eq!(shot.cards(), ["dueo-mobile.zob"]);
        shot.take(name);
        // Nothing fits this.
        shot.write("xx");
        shot.take(&format!("{name}-none"));
        assert_eq!(shot.cards(), Vec::<String>::new());
        assert_eq!(shot.label("home/none"), "No design fits “DUEOxx”");
        shot.press("enter");
        assert!(!shot.has("tab/0"));
        // First the words go, and then the keyboard is the window's again.
        shot.press("escape");
        assert_eq!(shot.cards(), before);
        shot.write("site");
        assert_eq!(shot.cards(), ["site.zob"]);
        shot.press("escape escape");
        shot.write("site");
        assert_eq!(shot.cards(), before);
    }
}

#[test]
fn the_arrow_keys_go_through_what_was_found() {
    let names: Vec<String> = (0..9).map(|at| format!("bill {at}.zob")).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let mut shot = Shot::at_home(&names);
    shot.click("home/find");
    shot.press("cmd-f");
    shot.write("bill");
    let all = shot.cards();
    assert_eq!(all.len(), 9);
    assert_eq!(next(&mut shot).as_ref(), Some(&all[0]));
    // As many are in a row as the arrow goes down by.
    let top = shot.place(("recent", 0_usize)).top();
    let row = (0..9_usize).filter(|at| shot.place(("recent", *at)).top() == top);
    let row = row.count();
    assert!(row > 1);
    shot.press("down");
    assert_eq!(next(&mut shot).as_ref(), Some(&all[row]));
    shot.press("right");
    assert_eq!(next(&mut shot).as_ref(), Some(&all[row + 1]));
    shot.press("up left enter");
    assert_eq!(shot.label("tab/0"), all[0]);
    // Whoever comes back sees all of them.
    shot.click("tab/home");
    assert_eq!(shot.cards().len(), 9);
    assert_eq!(next(&mut shot), None);
}

#[test]
fn what_the_arrow_keys_go_to_comes_into_view() {
    let names: Vec<String> = (0..24).map(|at| format!("bill {at}.zob")).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let mut shot = Shot::at_home(&names);
    shot.press("cmd-f");
    shot.write("bill");
    let home = shot.place("home/find");
    let height = shot.with(|_, window, _| window.viewport_size().height);
    for _ in 0..12 {
        shot.press("down");
        let at = with_home(&mut shot, |home, cx| home.seek.read(cx).at());
        let place = shot.place(("recent", at));
        assert!(
            place.top() > px(0.0) && place.bottom() < height,
            "{at}: {place:?}"
        );
    }
    assert!(shot.place("home/find").top() < home.top(), "it went along");
    // Something else to look for begins at the top again.
    shot.write(" 2");
    assert_eq!(shot.place("home/find").top(), home.top());
}

#[test]
fn a_click_opens_what_was_found_and_the_cross_shows_all() {
    let mut shot = Shot::at_home(&["bills.zob", "rent.zob", "food.zob"]);
    shot.come_to_front();
    shot.press("cmd-f");
    shot.write("rent");
    shot.click("home/all");
    assert_eq!(shot.cards().len(), 3);
    // One can type right on.
    shot.write("rent");
    let rent = shot.card("rent.zob");
    shot.click(rent);
    assert_eq!(shot.label("tab/0"), "rent.zob");
}

#[test]
fn what_is_done_with_a_card_counts_for_what_was_found() {
    let mut shot = Shot::at_home(&["bills.zob", "bills old.zob", "rent.zob"]);
    shot.press("cmd-f");
    shot.write("bills");
    assert_eq!(shot.cards(), ["bills.zob", "bills old.zob"]);
    shot.choose_for("bills old.zob", "Remove from this list");
    assert_eq!(shot.cards(), ["bills.zob"]);
    shot.choose_for("bills.zob", "Duplicate");
    assert_eq!(shot.cards(), ["bills.zob", "bills copy.zob"]);
    shot.choose_for("bills.zob", "Open");
    assert_eq!(shot.label("tab/0"), "bills.zob");
    shot.click("tab/home");
    assert_eq!(shot.cards().len(), 3);
}

#[test]
fn older_ones_are_found_that_are_not_shown() {
    let mut shot = Shot::blind();
    shot.settle();
    let count = MOST + 2;
    let shown = with_home(&mut shot, |home, cx| {
        let own = (0..count).map(|at| known(&format!("/work/design {at}.zob")));
        home.recent = own.collect();
        home.has_looked = true;
        cx.notify();
        home.shown(cx).len()
    });
    assert_eq!(shown, MOST);
    // That is under all of them.
    with_home(&mut shot, |home, cx| {
        home.scroll.set_offset(point(px(0.0), px(-1.0e5)));
        cx.notify();
    });
    assert_eq!(shot.label("home/more"), "Search finds 2 more designs.");
    let last = format!("design {}", count - 1);
    shot.press("cmd-f");
    shot.write(&last);
    assert_eq!(shot.cards(), [format!("{last}.zob")]);
    assert!(!shot.has("home/more"));
}

#[test]
fn there_is_nothing_to_look_through_at_first() {
    let mut shot = Shot::blind();
    shot.settle();
    assert!(!shot.has("home/find"));
    shot.press("cmd-f");
    shot.press("cmd-n");
    assert!(shot.has("tab/0"));
}

#[test]
fn in_a_design_the_same_keys_find_a_layer() {
    let mut shot = Shot::with_design(&[rect("one00000", 0.0, 0.0, 50.0, 50.0)]);
    shot.press("cmd-f");
    assert!(shot.has("find/close") && !shot.has("home/find"));
}

#[test]
fn a_folder_counts_and_the_ending_does_not() {
    let all = [known("/work/dueo/home.zob"), known("/work/rent/dueo.zob")];
    let names = |words: &str| -> Vec<String> {
        let found = fitting(&all, words);
        found.iter().map(|own| words_of(&own.path).0).collect()
    };
    assert_eq!(names("dueo"), ["dueo", "home"], "the name counts for more");
    assert_eq!(names("dueo rent"), ["dueo"]);
    assert_eq!(names("zob"), Vec::<String>::new());
    assert_eq!(names(" "), ["home", "dueo"]);
}

proptest! {
    #![proptest_config(config(128))]

    #[test]
    fn every_design_is_found_by_its_name(
        names in proptest::collection::vec("[a-zA-Z0-9éß]{1,8}( [a-z0-9]{1,5})?", 1..12),
        at: prop::sample::Index,
    ) {
        let all: Vec<Known> = names.iter().map(|own| known(&format!("/work/{own}.zob"))).collect();
        let own = &all[at.index(all.len())];
        let found = fitting(&all, &words_of(&own.path).0);
        prop_assert!(found.contains(&own));
        prop_assert!(found.iter().all(|own| all.contains(own)));
        prop_assert_eq!(fitting(&all, "").len(), all.len());
    }

    #[test]
    fn as_many_are_side_by_side_as_there_is_room_for(room in 0.0f32..4000.0) {
        #[expect(clippy::cast_precision_loss, reason = "there are a few")]
        let wide = |count: usize| count as f32 * (cards::WIDE + cards::GAP) - cards::GAP;
        let count = across(px(room));
        prop_assert!(count == 1 || wide(count) <= room + 0.01);
        prop_assert!(wide(count + 1) > room - 0.01);
    }
}
