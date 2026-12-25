//
//  Zoba
//  mac.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What an app does on a Mac that GPUI knows nothing of.

use std::path::{Path, PathBuf};

use gpui_kit::{App, WindowBackgroundAppearance};
use objc2::MainThreadMarker;
use objc2_app_kit::{NSAlert, NSApplication};
use objc2_foundation::NSString;

/// Whether a Zoba that is started twice hands its files to the first. The Mac
/// sees to that itself.
pub(super) const HANDS_OVER: bool = false;

/// Lets the Zoba that is running come to the front.
pub(super) const fn make_way() {}

/// How far from the side the tabs start, after the three buttons of the Mac.
pub(crate) const BEFORE_TABS: f32 = 90.0;

/// Whether the user is in Zoba, and not in another app.
pub(super) fn is_active() -> bool {
    // Only tests are on another thread.
    MainThreadMarker::new().is_none_or(|main| NSApplication::sharedApplication(main).isActive())
}

/// Tells the user something before there is a window, and waits until they have
/// read it.
pub(super) fn alert(title: &str, why: &str) {
    let Some(main) = MainThreadMarker::new() else {
        return;
    };
    let alert = NSAlert::new(main);
    alert.setMessageText(&NSString::from_str(title));
    alert.setInformativeText(&NSString::from_str(why));
    alert.runModal();
}

/// What is behind the panels.
pub(super) const fn background() -> WindowBackgroundAppearance {
    WindowBackgroundAppearance::Opaque
}

/// Where programs usually are.
pub(super) fn usual_folders(home: &Path) -> Vec<PathBuf> {
    vec![
        home.join(".local/bin"),
        "/opt/homebrew/bin".into(),
        "/usr/local/bin".into(),
        "/usr/bin".into(),
        "/bin".into(),
    ]
}

/// Where the `zoba` command can be that came with an app in this folder.
pub(super) fn commands_beside(folder: &Path) -> Vec<PathBuf> {
    let inside = folder.parent().map(|own| own.join("Resources/bin/zoba"));
    inside.into_iter().chain([folder.join("zoba")]).collect()
}

/// Whether there is time for something before Zoba ends.
pub(crate) const fn has_a_moment(_: &mut App) -> bool {
    true
}
