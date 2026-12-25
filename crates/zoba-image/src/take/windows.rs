//
//  Zoba
//  windows.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Has Windows read the pictures that Skia can't.

use zoba_draw::Format;
use zoba_windows::pictures::{self, CantRead};

use super::{CantTake, MOST};
use crate::Pixels;

#[path = "others.rs"]
mod others;

/// What to do with a picture that can't be read. Windows leaves some kinds to
/// extensions, which cost nothing or next to it.
pub(super) const INSTEAD: &str = "Install the HEIF, HEVC or AV1 extension from the Microsoft \
    Store, or save it as a PNG or a JPEG";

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
        // Skia may know it, and else this says what kind it is.
        Err(CantRead::Unknown) => others::again(bytes, ending, is_large),
        Err(CantRead::Broken(_)) => Err(CantTake::Unknown),
    }
}

#[cfg(test)]
#[path = "windows_tests.rs"]
mod tests;
