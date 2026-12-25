//
//  Zoba
//  windows.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What a shell knows on Windows.

use std::{
    ffi::{OsStr, OsString},
    process::Command,
    time::Duration,
};

pub(super) use zoba_windows::find;

/// The shell of whoever hasn't said which one they use.
#[must_use]
pub fn usual_shell() -> OsString {
    "cmd.exe".into()
}

/// Where programs are found. Windows keeps that for every program, so no shell
/// has to be asked, and it is up to date also when an agent was installed
/// while Zoba was open.
#[must_use]
pub fn path_of_shell(_: &OsStr, _: Duration) -> Option<OsString> {
    let path = zoba_windows::path_of_user();
    (!path.is_empty()).then_some(path)
}

/// Keeps a command from opening a window of its own.
pub(super) fn quiet(command: &mut Command) -> &mut Command {
    zoba_windows::quiet(command)
}
