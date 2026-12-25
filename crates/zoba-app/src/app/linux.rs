//
//  Zoba
//  linux.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What an app does on Linux that GPUI knows nothing of.

use std::path::{Path, PathBuf};

use gpui_kit::{App, GraphicalEnvironment, WindowBackgroundAppearance, WindowingRequest};
use notify_rust::Notification;
use zoba_linux::{Named, NoScreen, Screen};

/// Whether a Zoba that is started twice hands its files to the first.
pub(super) const HANDS_OVER: bool = true;

/// Lets the Zoba that is running come to the front.
pub(super) const fn make_way() {}

/// How far from the side the tabs start.
pub(crate) const BEFORE_TABS: f32 = 12.0;

/// What the window opens on. GPUI takes Wayland whenever it is named, stops
/// Zoba when nobody answers there, and does without a window when nothing is
/// named. So it only hears of what works.
pub(super) fn screen() -> Result<WindowingRequest, NoScreen> {
    let screen = Named::here().find()?;
    let all = GraphicalEnvironment::detect();
    Ok(WindowingRequest::Windowed(only(screen, all)))
}

fn only(screen: Screen, all: GraphicalEnvironment) -> GraphicalEnvironment {
    match screen {
        // Programs that Zoba starts may still want the other.
        Screen::Wayland => all,
        Screen::X11 => GraphicalEnvironment {
            wayland_display: None,
            ..all
        },
    }
}

/// Whether the user is in Zoba, and not in another app. Nobody but the user
/// asks for the window here.
pub(super) const fn is_active() -> bool {
    true
}

/// Tells the user something before there is a window, in the desktop's own way.
/// It is in the terminal already, for those who have one.
pub(super) fn alert(title: &str, words: &str) {
    let told = Notification::new()
        .appname("Zoba")
        .icon("zoba")
        .summary(title)
        .body(&plain(words))
        .show();
    if let Err(error) = told {
        eprintln!("the desktop can't show that: {error}");
    }
}

/// Desktops take some of these for marks.
fn plain(words: &str) -> String {
    let words = words.replace('&', "&amp;");
    words.replace('<', "&lt;").replace('>', "&gt;")
}

/// What is behind the panels.
pub(super) const fn background() -> WindowBackgroundAppearance {
    WindowBackgroundAppearance::Opaque
}

/// Where programs usually are.
pub(super) fn usual_folders(home: &Path) -> Vec<PathBuf> {
    vec![
        home.join(".local/bin"),
        "/usr/local/bin".into(),
        "/usr/bin".into(),
        "/bin".into(),
        "/snap/bin".into(),
    ]
}

/// Where the `zoba` command can be that came with an app in this folder.
pub(super) fn commands_beside(folder: &Path) -> Vec<PathBuf> {
    vec![folder.join("zoba")]
}

/// Whether there is time for something before Zoba ends.
pub(crate) const fn has_a_moment(_: &mut App) -> bool {
    true
}

#[cfg(test)]
#[path = "linux_tests.rs"]
mod tests;
