//
//  Zoba
//  unix.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What tells a Zoba without a window to stop on a Mac and on Linux: signals.

use std::{io, thread};

use signal_hook::{
    consts::{SIGHUP, SIGINT, SIGTERM},
    iterator::Signals,
};

/// Does something every time this program is told to stop.
pub(super) fn when_told(stop: impl Fn() + Send + Sync + 'static) -> io::Result<()> {
    let mut signals = Signals::new([SIGHUP, SIGINT, SIGTERM])?;
    thread::Builder::new().spawn(move || {
        for _ in signals.forever() {
            stop();
        }
    })?;
    Ok(())
}
