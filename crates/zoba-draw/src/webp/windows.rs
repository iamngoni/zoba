//
//  Zoba
//  windows.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! WebP on Windows, where the finished Skia comes without it.

use std::io::Cursor;

use image_webp::WebPDecoder;
use skia_safe::{
    AlphaType, ColorSpace, ColorType, Data, Image, ImageInfo, image::CachingHint, images,
};
use zoba_file::way_up;

/// The most pixels a picture can have. It is as many as in any other kind.
const MOST_PIXELS: usize = 400_000_000;

pub(super) fn opened(file: &[u8]) -> Option<Image> {
    if file.starts_with(b"RIFF") && file.get(8..12) == Some(b"WEBP") {
        return read(file);
    }
    images::deferred_from_encoded_data(Data::new_copy(file), None)
}

/// The first picture in a WebP file.
fn read(file: &[u8]) -> Option<Image> {
    let mut decoder = WebPDecoder::new(Cursor::new(file)).ok()?;
    let (w, h) = decoder.dimensions();
    let size = (usize::try_from(w).ok()?, usize::try_from(h).ok()?);
    if size.0.checked_mul(size.1)? > MOST_PIXELS {
        return None;
    }
    let space = decoder.icc_profile().ok().flatten();
    let space = space.and_then(|profile| ColorSpace::new_icc(&profile));
    let mut pixels = vec![0; decoder.output_buffer_size()?];
    decoder.read_image(&mut pixels).ok()?;
    let is_solid = !decoder.has_alpha();
    if is_solid {
        let colors = pixels.as_chunks::<3>().0;
        pixels = colors
            .iter()
            .flat_map(|[r, g, b]| [*r, *g, *b, 255])
            .collect();
    }
    let (pixels, (w, h)) = turned(pixels, size, way_up(file));
    let info = ImageInfo::new(
        (i32::try_from(w).ok()?, i32::try_from(h).ok()?),
        ColorType::RGBA8888,
        if is_solid {
            AlphaType::Opaque
        } else {
            AlphaType::Unpremul
        },
        space.unwrap_or_else(ColorSpace::new_srgb),
    );
    images::raster_from_data(&info, Data::new_copy(&pixels), w * 4)
}

/// Turns a picture the way up its camera says it was taken, from 1 to 8.
fn turned(pixels: Vec<u8>, (w, h): (usize, usize), way: u16) -> (Vec<u8>, (usize, usize)) {
    if way <= 1 || way > 8 {
        return (pixels, (w, h));
    }
    let own = pixels.as_chunks::<4>().0;
    let is_on_its_side = way >= 5;
    let (wide, high) = if is_on_its_side { (h, w) } else { (w, h) };
    let mut out = Vec::with_capacity(pixels.len());
    for y in 0..high {
        for x in 0..wide {
            // Where the pixel comes from.
            let (from_x, from_y) = match way {
                2 => (w - 1 - x, y),
                3 => (w - 1 - x, h - 1 - y),
                4 => (x, h - 1 - y),
                5 => (y, x),
                6 => (y, h - 1 - x),
                7 => (w - 1 - y, h - 1 - x),
                _ => (w - 1 - y, x),
            };
            out.extend_from_slice(&own[from_y * w + from_x]);
        }
    }
    (out, (wide, high))
}

/// Writes a WebP file. At 100 it is exact.
pub(crate) fn write(image: &Image, quality: u8) -> Option<Vec<u8>> {
    let (w, h) = (image.width(), image.height());
    let info = ImageInfo::new(
        (w, h),
        ColorType::RGBA8888,
        AlphaType::Unpremul,
        ColorSpace::new_srgb(),
    );
    let (w, h) = (u32::try_from(w).ok()?, u32::try_from(h).ok()?);
    let row = usize::try_from(w).ok()? * 4;
    let mut pixels = vec![0; row * usize::try_from(h).ok()?];
    if !image.read_pixels(&info, &mut pixels, row, (0, 0), CachingHint::Disallow) {
        return None;
    }
    let mut config = webp::WebPConfig::new().ok()?;
    if quality >= 100 {
        config.lossless = 1;
        // Also what one can't see.
        config.exact = 1;
        config.quality = 75.0;
    } else {
        config.quality = f32::from(quality);
    }
    // One without anything see-through is smaller when it doesn't say so.
    let solid;
    let encoder = if image.is_opaque() {
        let colors = pixels.as_chunks::<4>().0;
        solid = colors
            .iter()
            .flat_map(|[r, g, b, _]| [*r, *g, *b])
            .collect::<Vec<_>>();
        webp::Encoder::from_rgb(&solid, w, h)
    } else {
        webp::Encoder::from_rgba(&pixels, w, h)
    };
    encoder
        .encode_advanced(&config)
        .ok()
        .map(|file| file.to_vec())
}

#[cfg(test)]
#[path = "windows_tests.rs"]
mod tests;
