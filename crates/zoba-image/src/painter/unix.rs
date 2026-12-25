//
//  Zoba
//  unix.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Programs that end with everything they have started, on a Mac and on Linux.

use std::{
    os::unix::process::CommandExt as _,
    process::{Child, Command},
};

use rustix::process::{Pid, Signal, kill_process_group};

/// Has a program be in a group of its own, together with what it starts.
pub(super) fn apart(command: &mut Command) {
    command.process_group(0);
}

/// Ends that whole group.
pub(super) fn end(child: &mut Child) {
    if let Some(group) = i32::try_from(child.id()).ok().and_then(Pid::from_raw) {
        let _ = kill_process_group(group, Signal::KILL);
    }
}
