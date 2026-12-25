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
    time::Duration,
};

/// The shell of whoever hasn't said which one they use.
#[must_use]
pub fn usual_shell() -> OsString {
    "cmd.exe".into()
}

/// Where programs are found. Every app knows that on Windows, not only a shell.
#[must_use]
pub fn path_of_shell(_: &OsStr, _: Duration) -> Option<OsString> {
    std::env::var_os("PATH")
}
