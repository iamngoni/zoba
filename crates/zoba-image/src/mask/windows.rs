//
//  Zoba
//  windows.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What stands out in a picture on Windows. Its own way to say so only works on
//! the few computers with a chip for that, so it is done the way Linux does.

#[path = "others.rs"]
mod others;

use std::path::PathBuf;

use zoba_windows::{Folder, folder};

pub(crate) use self::others::mask;

/// Where Zoba keeps what it can fetch again: beside what else it has.
fn cache() -> Option<PathBuf> {
    Some(folder(Folder::LocalAppData)?.join("Zoba"))
}
