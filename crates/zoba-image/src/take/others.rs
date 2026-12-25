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

/// Writes a picture again: as the kind with this ending, or else as a PNG, and
/// no larger than anybody will see.
pub fn again(bytes: &[u8], ending: Option<&str>, is_large: bool) -> Result<Vec<u8>, CantTake> {
    let Some(image) = opened(bytes) else {
        return Err(kind_of(bytes).map_or(CantTake::Unknown, CantTake::Kind));
    };
    written(Pixels::of(&image)?, ending, is_large)
}

/// Writes pixels as a file that a design can have.
pub(super) fn written(
    picture: Pixels,
    ending: Option<&str>,
    is_large: bool,
) -> Result<Vec<u8>, CantTake> {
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

/// The pixels of a HEIC or an AVIF, the right way up and in the colours that
/// everybody has.
pub(super) fn photo(bytes: &[u8]) -> Option<Pixels> {
    let photo = heifer::decode_srgb(bytes).ok()?;
    let (width, height) = (photo.width, photo.height);
    Some(Pixels {
        width: usize::try_from(width).ok()?,
        height: usize::try_from(height).ok()?,
        data: photo.to_rgba8(),
    })
}

/// What a kind of picture that Skia can't read is called.
pub(super) fn kind_of(bytes: &[u8]) -> Option<&'static str> {
    if [b"II*\0", b"MM\0*", b"II+\0", b"MM\0+"]
        .iter()
        .any(|own| bytes.starts_with(*own))
    {
        return Some("TIFF");
    }
    let brand = bytes.get(4..12)?.strip_prefix(b"ftyp")?;
    match brand {
        b"avif" | b"avis" => Some("AVIF"),
        b"heic" | b"heix" | b"hevc" | b"hevx" | b"heim" | b"heis" | b"hevm" | b"hevs" | b"mif1"
        | b"msf1" => Some("HEIC"),
        _ => None,
    }
}
