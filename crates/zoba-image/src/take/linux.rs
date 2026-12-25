//
//  Zoba
//  linux.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! How pictures are written again on Linux. Skia reads the usual kinds. Photos of
//! phones and scans are read by Rust of others, and nothing has to be installed.

#[path = "others.rs"]
mod others;

use std::io::Cursor;

use image::{DynamicImage, ImageDecoder as _, codecs::tiff::TiffDecoder};
use skia_safe::{AlphaType, ColorSpace, ColorType, Data, ImageInfo, images::raster_from_data};

use super::CantTake;
use crate::Pixels;

/// What to do with a picture that can't be read.
pub(super) const INSTEAD: &str = "Save it as a PNG or a JPEG";

/// Writes a picture again: as the kind with this ending, or else as a PNG, and
/// no larger than anybody will see.
pub(super) fn again(
    bytes: &[u8],
    ending: Option<&str>,
    is_large: bool,
) -> Result<Vec<u8>, CantTake> {
    let picture = match others::kind_of(bytes) {
        Some("TIFF") => scan(bytes),
        Some(_) => photo(bytes),
        None => return others::again(bytes, ending, is_large),
    };
    others::written(picture.ok_or(CantTake::Unknown)?, ending, is_large)
}

/// The pixels of a HEIC or an AVIF, the right way up and in the colours that
/// everybody has.
fn photo(bytes: &[u8]) -> Option<Pixels> {
    let photo = heifer::decode_srgb(bytes).ok()?;
    let (width, height) = (photo.width, photo.height);
    Some(Pixels {
        width: usize::try_from(width).ok()?,
        height: usize::try_from(height).ok()?,
        data: photo.to_rgba8(),
    })
}

/// The pixels of a TIFF.
fn scan(bytes: &[u8]) -> Option<Pixels> {
    let mut scan = TiffDecoder::new(Cursor::new(bytes)).ok()?;
    let turned = scan.orientation().ok()?;
    let profile = scan.icc_profile().ok().flatten();
    let mut scan = DynamicImage::from_decoder(scan).ok()?;
    scan.apply_orientation(turned);
    let scan = scan.into_rgba8();
    let size = (
        i32::try_from(scan.width()).ok()?,
        i32::try_from(scan.height()).ok()?,
    );
    let color = profile.and_then(|own| ColorSpace::new_icc(&own));
    let color = color.unwrap_or_else(ColorSpace::new_srgb);
    let info = ImageInfo::new(size, ColorType::RGBA8888, AlphaType::Unpremul, color);
    let image = raster_from_data(&info, Data::new_copy(&scan), info.min_row_bytes())?;
    Pixels::of(&image).ok()
}
