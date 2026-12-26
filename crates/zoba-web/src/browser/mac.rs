//
//  Zoba
//  mac.rs
//
//  Created by Ngonidzashe Mangudya on 26/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Keeps the browser out of the Dock.
//!
//! macOS takes a program for what it says it is when it first makes itself
//! known. Chrome says it is an app, so the Dock shows an icon for it, and takes
//! it away a second later, once Chrome has said that it has no window. One that
//! has said so before it becomes Chrome never gets there. That is what this
//! program does: it starts once more, says it, and becomes the browser.
//!
//! Before macOS 27 that is forgotten when it becomes another program, so there
//! the icon is in the Dock for half a second, and then stays among the recent
//! apps if the Dock shows those. Nothing else keeps it away: an app around
//! Chrome that says it stays in the background would need Chrome's own name for
//! its helpers to find it, and then macOS and what people have installed with
//! Chrome could take it for theirs.

use std::{
    env,
    ffi::OsString,
    fs, io,
    os::unix::{fs::symlink, process::CommandExt as _},
    path::{Path, PathBuf},
    process::{Command, exit},
    sync::atomic::{AtomicBool, Ordering},
};

use objc2::MainThreadMarker;
use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy};

/// What this program is started with to become another one.
const BECOMES: &str = "--zoba-becomes";

/// Whether it would do that when it is started again.
static CAN: AtomicBool = AtomicBool::new(false);

/// Becomes the browser when this program was started for that, and doesn't come
/// back then.
pub fn stand_in() {
    let mut given = env::args_os().skip(1);
    if given.next().is_none_or(|own| own != BECOMES) {
        CAN.store(true, Ordering::Relaxed);
        return;
    }
    if let Some(own) = MainThreadMarker::new() {
        let app = NSApplication::sharedApplication(own);
        app.setActivationPolicy(NSApplicationActivationPolicy::Prohibited);
    }
    // Whoever waits for the browser hears that it has ended.
    if let Some(program) = given.next() {
        drop(Command::new(program).args(given).exec());
    }
    exit(1);
}

/// What comes before a browser and what it is given, so that it stays hidden.
/// Without this program's help that is nothing, and the browser still starts.
pub(super) fn before(profile: &Path) -> Vec<OsString> {
    if !CAN.load(Ordering::Relaxed) {
        return Vec::new();
    }
    let link = link(profile);
    link.map_or_else(|_| Vec::new(), |link| vec![link.into(), BECOMES.into()])
}

/// This program under another name. Under its own it would be the app it is a
/// part of, whose icon is in the Dock as well.
fn link(profile: &Path) -> io::Result<PathBuf> {
    let own = env::current_exe()?.canonicalize()?;
    let link = profile.join("Zoba");
    if fs::read_link(&link).is_ok_and(|to| to == own) {
        return Ok(link);
    }
    match fs::remove_file(&link) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
        _ => symlink(own, &link)?,
    }
    Ok(link)
}

#[cfg(test)]
#[path = "mac_tests.rs"]
mod tests;
