use gpui_kit::{Modifiers, point, px};
use serde_json::{Value as Json, json};
use zoba_hand::Tool;

use crate::{
    look::Wanted,
    shots::{Shot, dueo},
    testing::rect,
};

/// The kinds and names of what is on the page.
fn tops(shot: &mut Shot) -> Vec<(String, String)> {
    shot.hand(|hand| {
        let doc = hand.view().doc();
        let ids = doc.children(&hand.page().into()).iter();
        let layers = ids.filter_map(|id| doc.layer(*id));
        let all = layers.map(|own| {
            let json = own.to_json();
            let kind = json["type"].as_str().unwrap_or_default().to_owned();
            (kind, zoba_hand::name_of(doc, own))
        });
        all.collect()
    })
}

fn picked(shot: &mut Shot) -> Json {
    let id = shot.picked().pop().unwrap();
    shot.keys(&id)
}

#[test]
fn an_icon_is_found_and_put_on_the_page() {
    let mut shot = Shot::with_design(&[]);
    shot.click("tool/Icons");
    // All of them are there, by name.
    assert!(shot.has(("icon", 0_usize)) && shot.has(("icon", 17_usize)));
    shot.write("shopping cart");
    let first = shot.label(("icon", 0_usize));
    assert_eq!(first, "shopping-cart");
    shot.press("enter");
    assert!(!shot.has(("icon", 0_usize)), "it is done");
    let icon = ("icon".to_owned(), "shopping-cart".to_owned());
    assert_eq!(tops(&mut shot), [icon]);
    // What was put there is selected.
    assert_eq!(picked(&mut shot)["icon"], "shopping-cart");
}

#[test]
fn the_arrow_keys_go_through_the_icons() {
    let mut shot = Shot::with_design(&[]);
    shot.press("cmd-shift-i");
    shot.write("arrow");
    let label = |shot: &mut Shot, at: usize| shot.label(("icon", at));
    let (third, twelfth) = (label(&mut shot, 2), label(&mut shot, 11));
    // Sideways only counts once somebody is among them.
    shot.press("left");
    shot.press("down right right right up right right left");
    // One row down, three on, one row up, two on and one back.
    shot.press("left left");
    let is_at = shot.find(("icon", 2_usize)).selected();
    assert_eq!(is_at, Some(true));
    shot.press("down right enter");
    assert_ne!(third, twelfth);
    assert_eq!(picked(&mut shot)["icon"], twelfth.as_str());
}

#[test]
fn a_collection_can_be_picked_and_words_that_fit_nothing_say_so() {
    let mut shot = Shot::with_design(&[]);
    shot.click("tool/Icons");
    shot.click("pack/Phosphor");
    shot.write("house");
    shot.press("enter");
    let own = picked(&mut shot);
    assert_eq!(
        (&own["pack"], &own["icon"]),
        (&json!("phosphor"), &json!("house"))
    );
    shot.click("tool/Icons");
    // Material's are in a font, and nobody here has that.
    shot.click("pack/Material");
    assert!(!shot.has(("icon", 0_usize)));
    shot.click("pack/All");
    assert!(shot.has(("icon", 0_usize)));
    shot.write("qqqq");
    assert!(!shot.has(("icon", 0_usize)));
    shot.press("enter");
    assert!(shot.has("pack/All"), "there is nothing to take");
    shot.press("escape");
    assert!(!shot.has("pack/All"));
    assert_eq!(tops(&mut shot).len(), 1);
}

#[test]
fn what_is_clicked_goes_where_the_next_click_is() {
    let mut shot = Shot::with_design(&[]);
    shot.click("tool/Icons");
    shot.write("heart");
    shot.click(("icon", 0_usize));
    let is_ready = shot.hand(|hand| matches!(hand.tool(), Tool::Put(own) if &*own.name == "heart"));
    assert!(is_ready);
    assert_eq!(shot.find("tool/Icons").selected(), Some(true));
    let center = shot.canvas().center();
    shot.click_at(center + point(px(40.0), px(-30.0)));
    let icon = ("icon".to_owned(), "heart".to_owned());
    assert_eq!(tops(&mut shot), [icon]);
    assert!(shot.hand(|hand| *hand.tool() == Tool::Move));
}

#[test]
fn an_icon_is_dragged_into_a_frame() {
    let frame = json!({"id": "frame001", "type": "frame", "name": "Card", "x": 0, "y": 0,
        "w": 400, "h": 400, "fill": "#FFFFFF"});
    let mut shot = Shot::with_design(&[frame]);
    shot.click("tool/Icons");
    shot.write("heart");
    let from = shot.place(("icon", 0_usize)).center();
    // The middle of the frame is in the middle of the canvas.
    let to = shot.canvas().center();
    shot.drag(from, to, Modifiers::default());
    assert_eq!(picked(&mut shot)["in"], "frame001");
    assert!(shot.has(("icon", 0_usize)), "there may be more to drag");
}

#[test]
fn components_are_shown_and_used() {
    let mut shot = Shot::with_design(&dueo());
    shot.click("tool/Components");
    let names = [0_usize, 1].map(|at| shot.label(("part", at)));
    assert!(names.contains(&"Bill row".to_owned()), "{names:?}");
    shot.write("bill");
    assert_eq!(shot.label(("part", 0_usize)), "Bill row");
    shot.press("enter");
    let own = picked(&mut shot);
    assert_eq!(
        (&own["type"], &own["of"]),
        (&json!("use"), &json!("billrow1"))
    );
}

#[test]
fn a_component_of_a_library_is_used_by_its_name() {
    let mut shot = Shot::blind();
    let button = json!({"id": "button01", "type": "frame", "name": "Button", "component": true,
        "x": 0, "y": 0, "w": 120, "h": 40, "fill": "#174A34"});
    shot.room.add("kit.zob", &[button]);
    let design = shot.open("home.zob", &[rect("aaaaaaaa", 0.0, 0.0, 10.0, 10.0)]);
    shot.hand(|hand| {
        hand.edit("Added a library", |draft| {
            draft.add_library("kit", "kit.zob")?;
            Ok(())
        })
    });
    // The engine finds the file by itself.
    for _ in 0..200 {
        if !design.now().doc.linked().is_empty() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    shot.with(|shell, _, cx| {
        let board = shell.read(cx).board().cloned().unwrap();
        board.update(cx, crate::board::Board::catch_up);
    });
    shot.press("shift-i");
    shot.write("kit");
    assert_eq!(shot.label(("part", 0_usize)), "Button");
    shot.press("enter");
    assert_eq!(picked(&mut shot)["of"], "kit:button01");
}

#[test]
fn a_design_without_components_says_how_to_make_one() {
    let mut shot = Shot::with_design(&[]);
    shot.click("tool/Components");
    assert!(!shot.has(("part", 0_usize)));
    shot.press("escape");
    // The second press on the button closes it.
    shot.click("tool/Icons");
    shot.click("tool/Icons");
    assert!(!shot.has("pack/All"));
}

#[test]
fn the_lists_look_right() {
    for (wanted, name) in [(Wanted::Dark, "dark"), (Wanted::Light, "light")] {
        let mut shot = Shot::new(wanted, (1280.0, 800.0));
        shot.open("dueo.zob", &dueo());
        shot.click("tool/Icons");
        shot.write("home");
        shot.take(&format!("icons-{name}"));
        shot.press("escape");
        shot.click("tool/Components");
        shot.take(&format!("parts-{name}"));
    }
}
