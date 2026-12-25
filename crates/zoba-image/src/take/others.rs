//
//  Zoba
//  others.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Writes pictures again where the system has no program for that.

use zoba_draw::{Format, opened};

use super::super::{CantTake, MOST};
use crate::Pixels;

/// What to do with a picture that can't be read.
pub const INSTEAD: &str = "Save it as a PNG or a JPEG";

/// Writes a picture again: as the kind with this ending, or else as a PNG, and
/// no larger than anybody will see.
pub fn again(bytes: &[u8], ending: Option<&str>, is_large: bool) -> Result<Vec<u8>, CantTake> {
    let Some(image) = opened(bytes) else {
        return Err(kind_of(bytes).map_or(CantTake::Unknown, CantTake::Kind));
    };
    let picture = Pixels::of(&image)?;
    let picture = if is_large {
        picture.within(MOST)
    } else {
        picture
    };
    let format = match ending {
        Some("jpg") => Format::Jpeg(90),
        _ => Format::Png,
    };
    picture.file(format)
}

/// What a kind of picture that can't be read is called.
fn kind_of(bytes: &[u8]) -> Option<&'static str> {
    let brand = bytes.get(4..12)?;
    match brand {
        b"ftypheic" | b"ftypheix" | b"ftyphevc" | b"ftypmif1" | b"ftypmsf1" => Some("HEIC"),
        b"ftypavif" | b"ftypavis" => Some("AVIF"),
        _ if bytes.starts_with(b"II*\0") || bytes.starts_with(b"MM\0*") => Some("TIFF"),
        _ => None,
    }
}
