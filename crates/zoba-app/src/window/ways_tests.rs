//
//  Zoba
//  ways_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use std::path::PathBuf;

use gpui_kit::{Entity, TestAppContext, VisualTestContext};

use super::*;
use crate::{
    shots::asked,
    testing::{Room, rect},
};

/// Goes somewhere, and answers with a file when it is asked for one.
fn go(shell: &Entity<Shell>, goes: &Goes, file: Option<PathBuf>, cx: &mut VisualTestContext) {
    cx.update(|window, cx| shell.update(cx, |shell, cx| shell.go(goes, window, cx)));
    if matches!(goes, Goes::File(_)) {
        cx.simulate_path_prompt_response(move |options| {
            assert!(options.files && !options.directories && !options.multiple);
            file.map(|file| vec![file])
        });
    }
    cx.run_until_parked();
}

/// The libraries of the design in front, and what the window says.
fn now(shell: &Entity<Shell>, cx: &VisualTestContext) -> (Vec<(String, String)>, String) {
    shell.read_with(cx, |shell, cx| {
        let doc = shell.board().unwrap().read(cx).doc();
        let all = doc.libraries().iter();
        let all = all.map(|own| (own.name.to_string(), own.file.to_string()));
        let said = shell.message.as_ref();
        let said = said.map_or_default(|(own, _)| own.words.to_string());
        (all.collect(), said)
    })
}

#[gpui_kit::test]
fn a_library_is_chosen(cx: &mut TestAppContext) {
    let room = Room::new();
    let part = serde_json::json!({"id": "part0000", "type": "frame", "component": true,
        "w": 80, "h": 40});
    room.add("kit.zob", &[part]);
    room.add("other.zob", &[]);
    let home = room.add("home.zob", &[rect("one00000", 0.0, 0.0, 50.0, 50.0)]);
    let (shell, mut cx) = asked(&room, cx);
    cx.update(|window, cx| shell.update(cx, |shell, cx| shell.show(home, window, cx)));
    let file = |name: &str| Some(room.folder.join(name));
    let lines = |all: &[(&str, &str)]| -> Vec<(String, String)> {
        let own = |(name, file): &(&str, &str)| ((*name).to_owned(), (*file).to_owned());
        all.iter().map(own).collect()
    };
    go(&shell, &Goes::File(None), None, &mut cx);
    assert!(now(&shell, &cx).0.is_empty(), "somebody changed their mind");
    go(&shell, &Goes::File(None), file("kit.zob"), &mut cx);
    assert_eq!(now(&shell, &cx).0, lines(&[("kit", "kit.zob")]));
    // Another file for the same name.
    let kit = Goes::File(Some("kit".into()));
    go(&shell, &kit, file("other.zob"), &mut cx);
    assert_eq!(now(&shell, &cx).0, lines(&[("kit", "other.zob")]));
    // What can't be used is said, and nothing changes.
    for (name, said) in [
        ("home.zob", "That is this design itself."),
        (
            "app.pen",
            "Import that design first, and then use what comes of it.",
        ),
        (
            "me.png",
            "me.png isn't a design, so nothing in it can be used.",
        ),
    ] {
        go(&shell, &Goes::File(None), file(name), &mut cx);
        assert_eq!(now(&shell, &cx).1, said);
        assert_eq!(now(&shell, &cx).0, lines(&[("kit", "other.zob")]));
    }
    // It has a tab of its own when somebody goes there.
    go(&shell, &Goes::Library("kit".into()), None, &mut cx);
    let titles = shell.read_with(&cx, Shell::titles);
    assert_eq!(titles, ["home.zob", "other.zob"]);
    go(&shell, &Goes::Library("gone".into()), None, &mut cx);
    assert_eq!(shell.read_with(&cx, Shell::titles).len(), 2);
}

#[gpui_kit::test]
fn without_a_design_there_is_nowhere_to_go(cx: &mut TestAppContext) {
    let room = Room::new();
    let (shell, mut cx) = asked(&room, cx);
    let id = "gone0000".parse().unwrap();
    go(&shell, &Goes::Variables, None, &mut cx);
    go(&shell, &Goes::Comment(id), None, &mut cx);
    go(&shell, &Goes::Library("kit".into()), None, &mut cx);
    let file = room.folder.join("kit.zob");
    go(&shell, &Goes::File(None), Some(file), &mut cx);
    shell.read_with(&cx, |shell, cx| {
        assert!(shell.board().is_none() && shell.remark.is_none());
        assert!(shell.floats().read(cx).is_empty());
    });
}
