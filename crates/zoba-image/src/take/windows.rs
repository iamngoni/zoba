//
//  Zoba
//  windows.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Has Windows read the pictures that Skia can't. It leaves photos of phones to
//! extensions from its store. Without those, Rust of others reads them.

use zoba_draw::Format;
use zoba_windows::pictures::{self, CantRead};

use super::{CantTake, MOST};
use crate::Pixels;

#[path = "others.rs"]
mod others;

/// What to do with a picture that can't be read.
pub(super) const INSTEAD: &str = "Save it as a PNG or a JPEG";

/// Writes a picture again: as the kind with this ending, or else as a PNG, and
/// no larger than anybody will see.
pub(super) fn again(
    bytes: &[u8],
    ending: Option<&str>,
    is_large: bool,
) -> Result<Vec<u8>, CantTake> {
    if ending.is_some() {
        return others::again(bytes, ending, is_large);
    }
    let most = u32::try_from(MOST).unwrap_or(u32::MAX);
    match pictures::read(bytes, most) {
        Ok(own) => {
            let picture = Pixels {
                width: own.width as usize,
                height: own.height as usize,
                data: own.data,
            };
            picture.file(Format::Png)
        }
        Err(why) => match (others::kind_of(bytes), why) {
            (Some("HEIC" | "AVIF"), _) => {
                let picture = others::photo(bytes).ok_or(CantTake::Unknown)?;
                others::written(picture, ending, is_large)
            }
            // Skia may know it.
            (None, CantRead::Unknown) => others::again(bytes, ending, is_large),
            _ => Err(CantTake::Unknown),
        },
    }
}

#[cfg(test)]
#[path = "windows_tests.rs"]
mod tests;
