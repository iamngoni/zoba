//
//  Zoba
//  windows.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Programs that end when Zoba wants it, on Windows.

use std::process::{Child, Command};

/// Has a program be in a group of its own. Zoba can't do that on Windows yet.
pub(super) const fn apart(_: &mut Command) {}

/// Ends a program, but not yet what it has started.
pub(super) fn end(child: &mut Child) {
    let _ = child.kill();
}
