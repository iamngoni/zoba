//
//  Zoba
//  linux_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for what an app does on Linux.

use super::*;

#[test]
fn what_went_wrong_is_shown_as_it_is() {
    assert_eq!(plain("a < b & c > d"), "a &lt; b &amp; c &gt; d");
}

#[test]
fn programs_are_looked_for_where_linux_has_them() {
    let folders = usual_folders(Path::new("/home/me"));
    assert_eq!(folders[0], Path::new("/home/me/.local/bin"));
    assert!(folders.contains(&"/snap/bin".into()));
    assert_eq!(
        commands_beside(Path::new("/opt/zoba")),
        [Path::new("/opt/zoba/zoba")]
    );
}

#[test]
fn gpui_hears_nothing_of_a_wayland_that_is_gone() {
    let all = GraphicalEnvironment {
        wayland_display: Some("wayland-0".into()),
        x11_display: Some(":0".into()),
        xdg_runtime_dir: Some("/run/user/1000".into()),
        ..GraphicalEnvironment::default()
    };
    assert_eq!(
        only(Screen::Wayland, all.clone()).guess_compositor(),
        "Wayland"
    );
    let own = only(Screen::X11, all);
    assert_eq!(own.guess_compositor(), "X11");
    assert_eq!(own.x11_display, Some(":0".into()));
}
