//
//  Zoba
//  exports_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for getting files out of a design.

use std::fs;

use gpui_kit::{
    ClipboardEntry, ElementId, Entity, TestAppContext, VisualTestContext, test::TestWindowExt as _,
};
use serde_json::{Value as Json, json};
use zoba_doc::testing::path;

use super::*;
use crate::{
    shots::{Shot, asked},
    testing::{Room, rect},
};

fn cards() -> [Json; 2] {
    let mut all = [
        rect("rent0001", 0.0, 0.0, 40.0, 20.0),
        rect("fibre001", 60.0, 0.0, 40.0, 20.0),
    ];
    for (own, name) in all.iter_mut().zip(["Rent", "Fibre"]) {
        own["name"] = json!(name);
    }
    all
}

/// A window with a design, that can be asked where to put files.
struct Desk {
    room: Room,
    shell: Entity<Shell>,
    cx: VisualTestContext,
}

impl Desk {
    fn new(cx: &mut TestAppContext) -> Self {
        let room = Room::new();
        let design = room.add("home.zob", &cards());
        let (shell, mut cx) = asked(&room, cx);
        cx.update(|window, cx| shell.update(cx, |shell, cx| shell.show(design, window, cx)));
        Self { room, shell, cx }
    }

    fn pick(&mut self, layers: &[&str]) {
        let all = layers.iter().map(|own| path(own)).collect();
        self.cx.update(|_, cx| {
            let board = self.shell.read(cx).board().cloned().unwrap();
            board.update(cx, |board, cx| board.with(cx, |hand| hand.pick(all)));
        });
    }

    fn click(&mut self, id: impl Into<ElementId>) {
        self.cx.run_until_parked();
        self.cx.update(|window, cx| {
            window.render_frame(cx);
            window.click(id, cx);
        });
        self.cx.run_until_parked();
    }

    fn message(&mut self) -> String {
        self.cx.run_until_parked();
        self.cx.update(|window, cx| {
            window.render_frame(cx);
            window
                .find("message")
                .label()
                .unwrap_or_default()
                .to_owned()
        })
    }

    fn files(&self, folder: &str) -> Vec<String> {
        let all = fs::read_dir(self.room.folder.join(folder)).unwrap();
        let mut all: Vec<String> = all
            .map(|own| own.unwrap().file_name().into_string().unwrap())
            .collect();
        all.sort();
        all
    }
}

#[gpui_kit::test]
fn one_file_goes_where_somebody_says(cx: &mut TestAppContext) {
    let mut desk = Desk::new(cx);
    let out = desk.room.folder.join("out");
    fs::create_dir(&out).unwrap();
    desk.pick(&["rent0001"]);
    desk.click("export/these");
    assert!(desk.cx.did_prompt_for_new_path());
    // Somebody changes their mind.
    desk.cx.simulate_new_path_selection(|_| None);
    assert_eq!(desk.files("out").len(), 0);
    desk.click("export/these");
    let to = out.join("shot");
    let beside = desk.room.folder.clone();
    desk.cx.simulate_new_path_selection(move |folder| {
        assert_eq!(folder, beside, "it begins beside the design");
        Some(to)
    });
    assert_eq!(desk.message(), "Exported shot.png.");
    assert_eq!(desk.files("out"), ["shot.png"]);
    // The next time it begins there.
    let there = out.clone();
    desk.click("export/these");
    desk.cx.simulate_new_path_selection(move |folder| {
        assert_eq!(folder, there);
        Some(folder.join("again.PNG"))
    });
    desk.cx.run_until_parked();
    assert_eq!(desk.files("out"), ["again.PNG", "shot.png"]);
}

#[gpui_kit::test]
fn several_files_go_in_a_folder(cx: &mut TestAppContext) {
    let mut desk = Desk::new(cx);
    let out = desk.room.folder.join("out");
    fs::create_dir(&out).unwrap();
    let choose = |desk: &mut Desk, folder: Option<PathBuf>| {
        desk.click("export/these");
        desk.cx.simulate_path_prompt_response(move |options| {
            assert!(options.directories && !options.files && !options.multiple);
            folder.map(|own| vec![own])
        });
        desk.cx.run_until_parked();
    };
    choose(&mut desk, None);
    assert_eq!(desk.files("out").len(), 0);
    choose(&mut desk, Some(out.clone()));
    assert_eq!(desk.message(), "Exported 2 files to out.");
    assert_eq!(desk.files("out"), ["Fibre.png", "Rent.png"]);
    // What is there already is only replaced when somebody says so.
    fs::write(out.join("Rent.png"), "mine").unwrap();
    choose(&mut desk, Some(out.clone()));
    let asked = desk.cx.pending_prompt().unwrap().0;
    assert_eq!(asked, "2 of these files are in out already. Replace them?");
    desk.cx.simulate_prompt_answer("Cancel");
    desk.cx.run_until_parked();
    assert_eq!(fs::read(out.join("Rent.png")).unwrap(), b"mine");
    choose(&mut desk, Some(out.clone()));
    desk.cx.simulate_prompt_answer("Replace");
    desk.cx.run_until_parked();
    assert_ne!(fs::read(out.join("Rent.png")).unwrap(), b"mine");
    fs::remove_file(out.join("Fibre.png")).unwrap();
    choose(&mut desk, Some(out));
    let asked = desk.cx.pending_prompt().unwrap().0;
    assert_eq!(asked, "One of these files is in out already. Replace it?");
    desk.cx.simulate_prompt_answer("Replace");
}

#[gpui_kit::test]
fn what_was_chosen_is_there_the_next_time(cx: &mut TestAppContext) {
    let mut desk = Desk::new(cx);
    let how = |desk: &mut Desk| {
        desk.cx.update(|window, cx| {
            window.render_frame(cx);
            window
                .find("export/how")
                .label()
                .unwrap_or_default()
                .to_owned()
        })
    };
    assert_eq!(how(&mut desk), "PNG, 2x");
    desk.pick(&["rent0001"]);
    desk.click("export/how");
    desk.click("export/Code/CSS");
    assert_eq!(how(&mut desk), "CSS");
    desk.click("export/save");
    let to = desk.room.folder.join("rent.txt");
    desk.cx.simulate_new_path_selection(|_| Some(to));
    // It gets the ending it needs.
    assert_eq!(desk.message(), "Exported rent.txt.css.");
    let css = fs::read_to_string(desk.room.folder.join("rent.txt.css")).unwrap();
    assert!(css.starts_with(".rent {"), "{css}");
    desk.cx
        .executor()
        .advance_clock(std::time::Duration::from_secs(1));
    desk.cx.run_until_parked();
    let kept = settings::Settings::read(&desk.room.folder.join("settings.json"));
    assert_eq!(kept.export.of_layers(), "CSS");
    assert_eq!(kept.exports, Some(desk.room.folder.clone()));
}

#[gpui_kit::test]
fn a_file_that_cannot_be_made_says_why(cx: &mut TestAppContext) {
    let mut desk = Desk::new(cx);
    desk.pick(&["rent0001"]);
    desk.click("export/these");
    let folder = desk.room.folder.join("home.zob/no");
    desk.cx
        .simulate_new_path_selection(|_| Some(folder.join("a.png")));
    let said = desk.message();
    assert!(said.contains("a.png can't be written"), "{said}");
}

fn clipboard(shot: &mut Shot) -> ClipboardItem {
    shot.with(|_, _, cx| cx.read_from_clipboard()).unwrap()
}

#[test]
fn one_file_can_be_copied() {
    let mut shot = Shot::with_design(&cards());
    shot.pick(&["rent0001"]);
    shot.press("cmd-shift-e");
    assert_eq!(shot.label("export/title"), "Rent");
    shot.press("down right right cmd-c");
    assert_eq!(shot.label("message"), "Copied as CSS.");
    assert!(!shot.has("export/title"), "it is done");
    let words = clipboard(&mut shot).text().unwrap();
    assert!(words.starts_with(".rent {"), "{words}");
    // Of several sizes, the biggest is copied.
    shot.click("export");
    shot.click("export/1x");
    let shift = gpui_kit::Modifiers::shift();
    shot.click_with("export/3x", shift);
    assert_eq!(shot.label("export/about"), "40 × 20 to 120 × 60 pixels");
    shot.click("export/copy");
    assert_eq!(shot.label("message"), "Copied as PNG.");
    let picture = match clipboard(&mut shot).into_entries().next() {
        Some(ClipboardEntry::Image(image)) => image,
        other => panic!("{other:?}"),
    };
    let size = image::load_from_memory(&picture.bytes).unwrap();
    assert_eq!((size.width(), size.height()), (120, 60));
    for (kind, format) in [("JPEG", ImageFormat::Jpeg), ("WebP", ImageFormat::Webp)] {
        shot.click("export");
        shot.click(gpui_kit::SharedString::from(format!(
            "export/Pictures/{kind}"
        )));
        shot.click("export/copy");
        let entry = clipboard(&mut shot).into_entries().next();
        assert!(matches!(entry, Some(ClipboardEntry::Image(own)) if own.format == format));
    }
}

#[test]
fn layers_can_be_copied_as_code() {
    let mut shot = Shot::with_design(&cards());
    let act = |shot: &mut Shot, action: Box<dyn gpui_kit::Action>| {
        shot.with(|_, window, cx| window.dispatch_action(action, cx));
        shot.settle();
    };
    // Without anything selected there is nothing to copy.
    act(&mut shot, Box::new(crate::keys::CopyStyles));
    assert!(!shot.has("message"));
    shot.pick(&["rent0001"]);
    act(&mut shot, Box::new(crate::keys::CopyStyles));
    assert_eq!(shot.label("message"), "Copied as CSS.");
    let words = clipboard(&mut shot).text().unwrap();
    assert_eq!(words, "width: 40px;\nheight: 20px;\nbackground: #D0D4DA;\n");
    shot.pick(&["rent0001", "fibre001"]);
    act(&mut shot, Box::new(crate::keys::CopyDrawing));
    assert_eq!(shot.label("message"), "Copied as SVG.");
    let words = clipboard(&mut shot).text().unwrap();
    // Both of them, where they are.
    assert!(
        words.starts_with("<svg ") && words.contains("viewBox=\"0 0 100 20\""),
        "{words}"
    );
    shot.hand(|hand| hand.set("Hid it", &zoba_doc::testing::map(&json!({"hidden": true}))));
    act(&mut shot, Box::new(crate::keys::CopyStyles));
    assert!(shot.label("message").contains("It may be hidden"));
    act(&mut shot, Box::new(crate::keys::CopyDrawing));
    assert!(shot.label("message").contains("It may be hidden"));
}

#[test]
fn what_makes_no_sense_does_nothing() {
    let mut shot = Shot::with_design(&cards());
    shot.click("export");
    assert_eq!(shot.label("export/title"), "All 2 layers");
    // Two files can't be copied, and there are no variables.
    shot.press("cmd-c");
    shot.click("export/copy");
    shot.click("export/Variables/Dart");
    assert_eq!(shot.label("export/title"), "All 2 layers");
    assert!(!shot.has("message"));
    // A second press on the button closes it.
    shot.click("export");
    assert!(!shot.has("export/title"));
    let mut shot = Shot::with_design(&[]);
    shot.click("export");
    assert_eq!(shot.label("export/title"), "Nothing is on this page");
    assert_eq!(shot.label("export/look"), "There is nothing to export.");
    shot.press("enter");
    shot.click("export/save");
    assert!(shot.has("export/title"));
    shot.press("escape");
    shot.click("export/these");
    assert_eq!(shot.label("message"), "There is nothing to export.");
    // Without a design, there is nothing to press.
    let mut shot = Shot::blind();
    shot.press("cmd-shift-e");
    assert!(!shot.has("export/title"));
}

#[test]
fn what_was_written_is_said_in_a_few_words() {
    let written = |count: usize, notes: &[&str]| Written {
        first: "/Users/rudo/Downloads/home.html".into(),
        count,
        notes: notes.iter().map(ToString::to_string).collect(),
    };
    assert_eq!(written(1, &[]).words(), "Exported home.html.");
    assert_eq!(
        written(3, &["Google Fonts has no \"Georgia\""]).words(),
        "Exported 3 files to Downloads. Google Fonts has no \"Georgia\"."
    );
    assert_eq!(
        written(3, &["a", "b"]).words(),
        "Exported 3 files to Downloads. 2 things in it look a little different."
    );
}
