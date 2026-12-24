//
//  Zoba
//  picture.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Pictures for the window.

use std::{fs, path::Path, sync::Arc};

use gpui_kit::RenderImage;
use image::{Frame, RgbaImage};
use skia_safe::{AlphaType, ColorType, ImageInfo, image::CachingHint};

/// A picture from its pixels, with blue first.
#[must_use]
pub fn from_pixels(pixels: Vec<u8>, width: u32, height: u32) -> Option<Arc<RenderImage>> {
    // The window wants blue first as well, whatever the type is called.
    let image = RgbaImage::from_raw(width, height, pixels)?;
    Some(Arc::new(RenderImage::new([Frame::new(image)])))
}

/// Reads the file of a picture that a design is to have: what to call it, and
/// what is in it, as a design can keep it.
///
/// # Errors
///
/// Says when it can't be read, or isn't a picture.
pub fn read(path: &Path) -> Result<(String, Vec<u8>), String> {
    let file = path.file_name().unwrap_or_default().to_string_lossy();
    let bytes = fs::read(path).map_err(|error| error.to_string());
    let bytes = bytes.and_then(|bytes| {
        let taken = zoba_image::take_in(bytes);
        taken.map_err(|error| error.to_string())
    });
    let bytes = bytes.map_err(|error| format!("the picture {file} can't be used: {error}"))?;
    let name = path.file_stem().unwrap_or_default().to_string_lossy();
    Ok((name.into_owned(), bytes))
}

/// A picture that Skia has made.
#[must_use]
pub fn from_image(image: &skia_safe::Image) -> Option<Arc<RenderImage>> {
    let info = ImageInfo::new(
        image.dimensions(),
        ColorType::BGRA8888,
        AlphaType::Unpremul,
        None,
    );
    let (width, height) = (image.width(), image.height());
    let row = usize::try_from(width).ok()? * 4;
    let mut pixels = vec![0; row * usize::try_from(height).ok()?];
    let is_read = image.read_pixels(&info, &mut pixels, row, (0, 0), CachingHint::Allow);
    is_read.then(|| from_pixels(pixels, width.try_into().ok()?, height.try_into().ok()?))?
}

/// A picture from what is in a file, such as a PNG.
#[must_use]
pub fn from_file(bytes: &[u8]) -> Option<Arc<RenderImage>> {
    let mut image = image::load_from_memory(bytes).ok()?.into_rgba8();
    for pixel in image.pixels_mut() {
        pixel.0.swap(0, 2);
    }
    Some(Arc::new(RenderImage::new([Frame::new(image)])))
}
