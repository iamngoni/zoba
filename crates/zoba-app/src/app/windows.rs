//
//  Zoba
//  windows.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What an app does on Windows that GPUI knows nothing of.

use std::path::{Path, PathBuf};

use gpui_kit::{App, WindowBackgroundAppearance};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows::Win32::{
    Foundation::HWND,
    UI::WindowsAndMessaging::{GetSystemMetrics, SM_SHUTTINGDOWN, SW_HIDE, ShowWindow},
};
pub(super) use zoba_windows::{alert, let_in_front as make_way};

/// Whether a Zoba that is started twice hands its files to the first.
pub(super) const HANDS_OVER: bool = true;

/// How far from the side the tabs start.
pub(crate) const BEFORE_TABS: f32 = 6.0;

/// Whether the user is in Zoba, and not in another app. Nobody but the user
/// asks for the window here.
pub(super) const fn is_active() -> bool {
    true
}

/// What is behind the panels: the canvas, when GPUI lets it through.
pub(super) fn background() -> WindowBackgroundAppearance {
    if crate::canvas::surface::is_clear() {
        WindowBackgroundAppearance::Transparent
    } else {
        WindowBackgroundAppearance::Opaque
    }
}

/// Where programs usually are.
pub(super) fn usual_folders(home: &Path) -> Vec<PathBuf> {
    // Where npm, Bun and Scoop put theirs, and Claude itself.
    let own = [
        "AppData/Roaming/npm",
        ".local/bin",
        ".bun/bin",
        "scoop/shims",
        "AppData/Local/Microsoft/WinGet/Links",
    ];
    own.map(|own| home.join(own).components().collect()).into()
}

/// Where the `zoba` command can be that came with an app in this folder.
pub(super) fn commands_beside(folder: &Path) -> Vec<PathBuf> {
    vec![folder.join("zoba.exe")]
}

/// Whether there is time for something before Zoba ends. When the user leaves
/// Windows there isn't. Otherwise the window goes at once, because an installer
/// takes a few seconds.
pub(crate) fn has_a_moment(cx: &mut App) -> bool {
    // SAFETY: it only says something.
    if unsafe { GetSystemMetrics(SM_SHUTTINGDOWN) } != 0 {
        return false;
    }
    for own in cx.windows() {
        let hidden = own.update(cx, |_, window, _| {
            // There are two of this name.
            let own = HasWindowHandle::window_handle(window);
            if let Ok(RawWindowHandle::Win32(own)) = own.map(|own| own.as_raw()) {
                let own = HWND(own.hwnd.get() as *mut _);
                // SAFETY: the window is there for as long as this runs.
                let _ = unsafe { ShowWindow(own, SW_HIDE) };
            }
        });
        // One that is closed already is gone.
        hidden.ok();
    }
    true
}
