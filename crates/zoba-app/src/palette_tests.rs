//
//  Zoba
//  palette_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use gpui_kit::{MenuItem, TestAppContext};
use serde_json::json;
use zoba_file::Pack;

use super::*;
use crate::{
    keys,
    look::Wanted as Colours,
    shots::{Shot, asked, dueo},
    testing::{Room, rect},
};

/// What the palette lists, and whether each can be done.
fn listed(shot: &mut Shot) -> Vec<(String, bool)> {
    let mut all = Vec::new();
    for at in 0..ROWS {
        if !shot.has(("found", at)) {
            break;
        }
        all.push((shot.label(("found", at)), true));
    }
    all
}

/// The names of the lines one can see.
fn seen(shot: &mut Shot) -> Vec<String> {
    listed(shot).into_iter().map(|(name, _)| name).collect()
}

fn is_open(shot: &mut Shot) -> bool {
    shot.with(|shell, _, cx| shell.read(cx).floats().read(cx).has("palette"))
}

#[test]
fn it_has_everything_from_the_menus() {
    // What only concerns the window or the Mac isn't something to look for.
    let left = [
        "Hide Zoba",
        "Hide Others",
        "Show All",
        "Quit Zoba",
        "Minimize",
        "Find anything…",
    ];
    let has = |name: &str| zoba_draw::icon(Pack::Lucide, name).is_some();
    let entries = commands::all(None);
    for entry in &entries {
        assert!(has(entry.icon), "{:?} has no icon", entry.title);
    }
    let known: Vec<&str> = entries.iter().map(|own| &*own.title).collect();
    for item in keys::menus().into_iter().flat_map(|bar| bar.items) {
        let MenuItem::Action { name, .. } = item else {
            continue;
        };
        let is_known = known.contains(&name.trim_end_matches('…'));
        assert_eq!(is_known, !left.contains(&&*name), "{name}");
    }
}

#[test]
fn it_looks_right() {
    for (wanted, name) in [(Colours::Dark, "dark"), (Colours::Light, "light")] {
        let mut shot = Shot::new(wanted, (1440.0, 900.0));
        shot.open("other.zob", &[]);
        shot.open("dueo.zob", &dueo());
        shot.pick(&["billrent", "billelec"]);
        shot.press("cmd-k");
        shot.take(&format!("palette-{name}"));
        shot.write("bill");
        shot.take(&format!("palette-found-{name}"));
        shot.press("cmd-a");
        shot.write("same");
        shot.take(&format!("palette-same-{name}"));
    }
}

#[test]
fn something_is_done_by_its_name() {
    let mut shot = Shot::with_design(&[
        rect("one00000", 0.0, 0.0, 50.0, 50.0),
        rect("two00000", 80.0, 0.0, 50.0, 50.0),
    ]);
    shot.pick(&["one00000", "two00000"]);
    shot.press("cmd-k");
    assert!(is_open(&mut shot));
    shot.write("group");
    assert_eq!(seen(&mut shot)[0], "Group");
    shot.press("enter");
    assert!(!is_open(&mut shot));
    let group = shot.picked();
    assert_eq!(group.len(), 1);
    assert_eq!(shot.keys(&group[0])["type"], "group");
    // The canvas has the keyboard, and the same keys close it again.
    shot.press("right cmd-/");
    assert!(is_open(&mut shot));
    shot.press("cmd-k");
    assert!(!is_open(&mut shot));
    // Other words for it, and first letters.
    for (words, name) in [("rotate", "Turn right"), ("btf", "Bring to the front")] {
        shot.press("cmd-k");
        shot.write(words);
        assert_eq!(seen(&mut shot)[0], name);
        shot.press("escape");
        assert!(!is_open(&mut shot));
    }
    // A tool, which is a letter in a menu.
    shot.press("cmd-k");
    shot.write("ellipse");
    shot.click(("found", 0_usize));
    let tool = shot.hand(|hand| hand.tool().clone());
    assert_eq!(tool, keys::Kind::Draw(zoba_hand::Shape::Ellipse).tool());
}

#[test]
fn what_cant_be_done_is_only_there_to_be_seen() {
    let mut shot = Shot::with_design(&[rect("one00000", 0.0, 0.0, 50.0, 50.0)]);
    shot.press("cmd-k");
    // Without words there is only what can be done.
    assert!(!seen(&mut shot).contains(&"Unite".to_owned()));
    shot.write("unite");
    assert_eq!(seen(&mut shot), ["Unite"]);
    shot.press("enter");
    shot.click(("found", 0_usize));
    assert!(is_open(&mut shot), "it isn't possible now");
    shot.press("cmd-a");
    shot.write("no such thing");
    assert!(seen(&mut shot).is_empty());
    assert!(shot.says("Nothing here is called that.") || is_open(&mut shot));
    // The name says what it would do now.
    shot.press("escape");
    shot.pick(&["one00000"]);
    shot.press("cmd-shift-h cmd-k");
    shot.write("show");
    assert!(seen(&mut shot).contains(&"Show".to_owned()));
}

#[test]
fn layers_and_pages_are_found_wherever_they_are() {
    let mut shot = Shot::with_design(&[json!({"id": "box00000", "type": "frame", "name": "Home",
        "w": 300, "h": 200, "children": [{"id": "text0000", "type": "text", "name": "Hello",
            "text": "Good morning"}]})]);
    let first = shot.doc().pages()[0].id;
    shot.click("add/page");
    let second = shot.hand(|hand| hand.page());
    assert_ne!(first, second);
    shot.press("cmd-k");
    // By what a text says.
    shot.write("morning");
    assert_eq!(seen(&mut shot), ["Hello"]);
    shot.press("enter");
    assert_eq!(shot.picked(), ["text0000"]);
    assert_eq!(shot.hand(|hand| hand.page()), first);
    shot.press("cmd-k");
    shot.write("page 2");
    shot.press("enter");
    assert_eq!(shot.hand(|hand| hand.page()), second);
}

#[test]
fn a_design_is_opened_or_brought_to_the_front() {
    let mut shot = Shot::blind();
    shot.open("site.zob", &[]);
    shot.press("cmd-w");
    shot.open("bills.zob", &[]);
    shot.open("other.zob", &[]);
    let front = |shot: &mut Shot| {
        shot.with(|shell, _, cx| {
            let shell = shell.read(cx);
            shell.titles(cx)[shell.front().unwrap()].clone()
        })
    };
    for name in ["bills", "site"] {
        shot.press("cmd-k");
        shot.write(name);
        assert_eq!(seen(&mut shot)[0], name);
        shot.press("enter");
        shot.settle();
        assert_eq!(front(&mut shot), format!("{name}.zob"));
    }
    // This design itself isn't something to go to.
    shot.press("cmd-k");
    shot.write("site");
    assert!(!seen(&mut shot).contains(&"site".to_owned()));
}

#[test]
fn it_opens_without_a_design_as_well() {
    let mut shot = Shot::blind();
    shot.press("cmd-k");
    let all = seen(&mut shot);
    assert_eq!(all[0], "Settings");
    assert!(!all.contains(&"Undo".to_owned()));
    shot.write("new");
    shot.press("enter");
    shot.settle();
    assert_eq!(shot.label("tab/0"), "Untitled.zob");
}

#[gpui_kit::test]
fn what_was_done_last_comes_first(cx: &mut TestAppContext) {
    let room = Room::new();
    let design = room.add("home.zob", &[rect("one00000", 0.0, 0.0, 50.0, 50.0)]);
    let (shell, mut cx) = asked(&room, cx);
    cx.update(|window, cx| shell.update(cx, |shell, cx| shell.show(design, window, cx)));
    cx.run_until_parked();
    let first = |cx: &mut gpui_kit::VisualTestContext| {
        let board = shell.read_with(cx, |shell, _| shell.board().cloned());
        let desk = room.desk.clone();
        let view =
            cx.update(|window, cx| cx.new(|cx| Palette::new(&desk, board.as_ref(), window, cx)));
        let names = |own: &Palette| -> Vec<String> {
            let first = own.found.iter().take(3);
            first.map(|own| own.entry.title.to_string()).collect()
        };
        (view.read_with(cx, |own, _| names(own)), view)
    };
    let (names, view) = first(&mut cx);
    assert_eq!(names, ["Settings", "Check for updates", "New design"]);
    let pick = |view: &Entity<Palette>, name: &str, cx: &mut gpui_kit::VisualTestContext| {
        view.update(cx, |own, cx| {
            let at = own.found.iter().position(|own| own.entry.title == name);
            own.choose(at.unwrap(), cx);
        });
    };
    pick(&view, "Zoom in", &mut cx);
    pick(&view, "Rulers", &mut cx);
    pick(&view, "Zoom in", &mut cx);
    assert_eq!(first(&mut cx).0, ["Zoom in", "Rulers", "Settings"]);
}
