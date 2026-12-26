//
//  Zoba
//  windows.rs
//
//  Created by Ngonidzashe Mangudya on 26/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! The Recycle Bin.

use std::{io, path::Path};

use super::There;

/// Puts a file in the Recycle Bin.
pub(super) fn throw(path: &Path, _: i64) -> io::Result<There> {
    zoba_windows::recycle(path).map(There::Binned)
}
