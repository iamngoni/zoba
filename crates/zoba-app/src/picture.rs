//
//  Zoba
//  picture.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Pictures for the window.

use std::sync::Arc;

use gpui_kit::RenderImage;
use image::{Frame, RgbaImage};

/// A picture from its pixels, with blue first.
#[must_use]
pub fn from_pixels(pixels: Vec<u8>, width: u32, height: u32) -> Option<Arc<RenderImage>> {
    // The window wants blue first as well, whatever the type is called.
    let image = RgbaImage::from_raw(width, height, pixels)?;
    Some(Arc::new(RenderImage::new([Frame::new(image)])))
}
