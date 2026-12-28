//
//  Zoba
//  windows.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Shortcuts on Windows.

#[path = "others.rs"]
mod others;

pub use self::others::{shown, typed};

/// What shows a file in the folder it is in.
pub(crate) const SHOW_FILE: &str = "Show in Explorer";
/// What throws a file away.
pub(crate) const THROW_AWAY: &str = "Move to Recycle Bin";
/// Where it is then.
pub(crate) const TRASH: &str = "the Recycle Bin";
