//
//  Zoba
//  main.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! The Zoba app.

// Windows would open a window for the command line as well.
#![cfg_attr(windows, windows_subsystem = "windows")]

use std::process::ExitCode;

fn main() -> ExitCode {
    // It may have been started to become the browser that reads web pages.
    zoba_web::stand_in();
    zoba_app::app::run()
}
