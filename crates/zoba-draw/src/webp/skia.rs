//
//  Zoba
//  skia.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! WebP where Skia knows it by itself.

use skia_safe::{
    Data, Image, images,
    webp_encoder::{self, Compression},
};

pub(super) fn opened(file: &[u8]) -> Option<Image> {
    images::deferred_from_encoded_data(Data::new_copy(file), None)
}

/// Writes a WebP file. At 100 it is exact.
pub(crate) fn write(image: &Image, quality: u8) -> Option<Vec<u8>> {
    let options = webp_encoder::Options {
        quality: f32::from(quality),
        compression: if quality >= 100 {
            Compression::Lossless
        } else {
            Compression::Lossy
        },
        ..webp_encoder::Options::default()
    };
    let data = webp_encoder::encode_image(None, image, &options)?;
    Some(data.as_bytes().to_vec())
}
