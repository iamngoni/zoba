//
//  Zoba
//  linux.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Shortcuts on Linux.

#[path = "others.rs"]
mod others;

pub use self::others::{shown, typed};

/// What shows a file in the folder it is in.
pub(crate) const SHOW_FILE: &str = "Show in its folder";
/// What throws a file away.
pub(crate) const THROW_AWAY: &str = "Move to Trash";
/// Where it is then.
pub(crate) const TRASH: &str = "the Trash";
