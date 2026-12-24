//
//  Zoba
//  files_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use gpui_kit::{Entity, TestAppContext, VisualTestContext, WindowAppearance};
use serde_json::json;

use super::*;
use crate::{
    look,
    shots::Shot,
    testing::{Room, rect},
    ui::{swatch::Swatches, typist},
    window::Drawn,
};

#[test]
fn it_is_known_what_a_file_is() {
    let sort = |name: &str| Sort::of(FilePath::new(name));
    assert_eq!(sort("/a/home.zob"), Sort::Zob);
    assert_eq!(sort("home.PEN"), Sort::Pen);
    assert_eq!(sort("IMG_0042.HEIC"), Sort::Picture);
    assert_eq!(sort("notes.txt"), Sort::Other);
    assert_eq!(sort("zob"), Sort::Other);
    assert_eq!(name_of(FilePath::new("/a/b/home.zob")), "home.zob");
    assert_eq!(sentence("it isn't there"), "It isn't there.");
    assert_eq!(sentence("Gone."), "Gone.");
}

#[test]
fn addresses_are_paths_again() {
    let urls = [
        "file:///Users/rudo/My%20designs/caf%C3%A9.zob",
        "https://example.com/home.zob",
        "file:///100%.zob",
    ];
    let paths = paths_of(&urls.map(str::to_owned));
    let own = ["/Users/rudo/My designs/café.zob", "/100%.zob"];
    assert_eq!(paths, own.map(PathBuf::from));
}

fn message(shot: &mut Shot) -> String {
    shot.settle();
    shot.label("message")
}

fn open(shot: &mut Shot, names: &[&str]) {
    let paths = names.iter().map(|own| shot.room.folder.join(own)).collect();
    shot.with(|shell, window, cx| {
        shell.update(cx, |shell, cx| shell.open(paths, window, cx));
    });
    shot.settle();
}

fn tabs(shot: &mut Shot) -> Vec<String> {
    shot.with(|shell, _, cx| shell.read(cx).titles(cx))
}

#[test]
fn a_new_design_is_there_at_once() {
    let mut shot = Shot::blind();
    shot.press("cmd-n");
    shot.press("cmd-n");
    assert_eq!(tabs(&mut shot), ["Untitled.zob", "Untitled 2.zob"]);
    let folder = shot.room.desk.engine().places().designs.clone();
    assert!(folder.join("Untitled 2.zob").is_file());
}

#[test]
fn a_design_of_pens_becomes_one_of_ours() {
    let mut shot = Shot::blind();
    let frame = json!({"type": "frame", "id": "home", "name": "Home", "width": 402,
        "height": 874, "children": []});
    let pen = json!({"version": "2.28", "children": [frame]});
    std::fs::write(shot.room.folder.join("app.pen"), pen.to_string()).unwrap();
    open(&mut shot, &["app.pen"]);
    assert_eq!(tabs(&mut shot), ["app.zob"]);
    assert_eq!(message(&mut shot), "Everything came in as it was.");
    // The second time it is there already.
    shot.press("cmd-w");
    open(&mut shot, &["app.pen"]);
    assert_eq!(tabs(&mut shot), ["app.zob"]);
    assert!(message(&mut shot).contains("imported before"));
    std::fs::write(shot.room.folder.join("odd.pen"), "Rent").unwrap();
    open(&mut shot, &["odd.pen"]);
    assert!(message(&mut shot).contains("odd.pen"));
    open(&mut shot, &["notes.txt"]);
    assert_eq!(message(&mut shot), "Zoba can't open notes.txt.");
    assert_eq!(tabs(&mut shot), ["app.zob"]);
}

/// A window that can be asked for files, which the others can't.
fn asked(room: &Room, cx: &mut TestAppContext) -> (Entity<Shell>, VisualTestContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        typist::init(cx);
        crate::keys::init(cx);
        look::wear(look::Wanted::Dark, WindowAppearance::Light, cx);
        cx.set_global(Swatches::new(room.desk.studio().stock()));
        settings::open(room.folder.join("settings.json"), cx);
    });
    let desk = room.desk.clone();
    let mut shell = None;
    let window = cx.add_window(|window, cx| {
        let own = cx.new(|cx| Shell::new(&desk, Drawn::Blind, window, cx));
        shell = Some(own.clone());
        gpui_kit::component::Root::new(own, window, cx)
    });
    let own = VisualTestContext::from_window(window.into(), cx);
    (shell.unwrap(), own)
}

#[gpui_kit::test]
fn files_are_chosen(cx: &mut TestAppContext) {
    let room = Room::new();
    room.add("home.zob", &[rect("one00000", 0.0, 0.0, 50.0, 50.0)]);
    drop(room.desk.engine().shut_down());
    let (shell, mut cx) = asked(&room, cx);
    let titles = |cx: &mut VisualTestContext| {
        cx.run_until_parked();
        shell.read_with(cx, Shell::titles)
    };
    let home = room.folder.join("home.zob");
    cx.update(|window, cx| shell.update(cx, |shell, cx| shell.choose_files(window, cx)));
    cx.simulate_path_prompt_response(|_| None);
    assert!(titles(&mut cx).is_empty(), "somebody changed their mind");
    cx.update(|window, cx| shell.update(cx, |shell, cx| shell.choose_files(window, cx)));
    let own = home.clone();
    cx.simulate_path_prompt_response(move |options| {
        assert!(options.multiple && options.files && !options.directories);
        Some(vec![own])
    });
    assert_eq!(titles(&mut cx), ["home.zob"]);
    // It moves, with everything there is to undo.
    cx.update(|window, cx| shell.update(cx, |shell, cx| shell.move_design(window, cx)));
    cx.run_until_parked();
    cx.simulate_new_path_selection(|folder| Some(folder.join("start")));
    assert_eq!(titles(&mut cx), ["start.zob"], "the ending is added");
    assert!(!home.exists() && room.folder.join("start.zob").is_file());
    // A copy is open from then on.
    cx.update(|window, cx| shell.update(cx, |shell, cx| shell.copy_design(window, cx)));
    cx.run_until_parked();
    cx.simulate_new_path_selection(|folder| Some(folder.join("copy.zob")));
    assert_eq!(titles(&mut cx), ["start.zob", "copy.zob"]);
    // It says what can't be.
    let there = room.folder.join("copy.zob");
    cx.update(|window, cx| shell.update(cx, |shell, cx| shell.copy_design(window, cx)));
    cx.run_until_parked();
    cx.simulate_new_path_selection(|_| Some(there));
    assert_eq!(titles(&mut cx).len(), 2);
    // What is open is remembered.
    cx.executor()
        .advance_clock(std::time::Duration::from_secs(1));
    cx.run_until_parked();
    let kept = settings::Settings::read(&room.folder.join("settings.json"));
    let both = ["start.zob", "copy.zob"].map(|name| room.folder.join(name));
    assert_eq!((kept.open.as_slice(), kept.front), (&both[..], 1));
}

#[gpui_kit::test]
fn pictures_are_chosen(cx: &mut TestAppContext) {
    let room = Room::new();
    let (shell, mut cx) = asked(&room, cx);
    let drawing = room.folder.join("logo.svg");
    std::fs::write(&drawing, r#"<svg viewBox="0 0 40 20"/>"#).unwrap();
    cx.update(|window, cx| shell.update(cx, |shell, cx| shell.choose_pictures(window, cx)));
    cx.simulate_path_prompt_response(move |_| Some(vec![drawing]));
    cx.run_until_parked();
    // Without a design there is one now.
    let (titles, layers) = shell.read_with(&cx, |shell, cx| {
        let count = shell
            .board()
            .map(|board| board.read(cx).doc().layer_count());
        (shell.titles(cx), count)
    });
    assert_eq!(titles, ["Untitled.zob"]);
    assert_eq!(layers, Some(1));
}
