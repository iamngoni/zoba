//
//  Zoba
//  linux.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! How pictures are written again on Linux.

#[path = "others.rs"]
mod others;

pub(super) use self::others::again;

/// What to do with a picture that can't be read.
pub(super) const INSTEAD: &str = "Save it as a PNG or a JPEG";
