//
//  Zoba
//  linux.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What an app does on Linux that GPUI knows nothing of.

use std::path::{Path, PathBuf};

use gpui_kit::WindowBackgroundAppearance;

/// Whether a Zoba that is started twice hands its files to the first.
pub(super) const HANDS_OVER: bool = true;

/// Lets the Zoba that is running come to the front.
pub(super) const fn make_way() {}

/// How far from the side the tabs start.
pub(crate) const BEFORE_TABS: f32 = 12.0;

/// Whether the user is in Zoba, and not in another app. Nobody but the user
/// asks for the window here.
pub(super) const fn is_active() -> bool {
    true
}

/// Tells the user something before there is a window. It is in the terminal
/// already, and there is no box for it yet.
pub(super) const fn alert(_: &str, _: &str) {}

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
