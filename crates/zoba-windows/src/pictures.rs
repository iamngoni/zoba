//
//  Zoba
//  pictures.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Reads pictures of every kind this PC can read.
//!
//! Windows reads TIFF by itself. HEIC, AVIF and what cameras make come with
//! extensions from its store, which many PCs have and some don't.

use thiserror::Error;
use windows::{
    Graphics::Imaging::{
        BitmapAlphaMode, BitmapDecoder, BitmapInterpolationMode, BitmapPixelFormat,
        BitmapTransform, ColorManagementMode, ExifOrientationMode,
    },
    Storage::Streams::{DataWriter, InMemoryRandomAccessStream},
    Win32::Foundation::{
        WINCODEC_ERR_COMPONENTINITIALIZEFAILURE, WINCODEC_ERR_COMPONENTNOTFOUND,
        WINCODEC_ERR_UNKNOWNIMAGEFORMAT,
    },
};

/// Why a picture can't be read.
#[derive(Clone, Debug, Error, PartialEq, Eq)]
pub enum CantRead {
    /// Nothing on this PC can read this kind.
    #[error("nothing on this PC can read this kind of picture")]
    Unknown,
    /// It is damaged.
    #[error("{0}")]
    Broken(String),
}

impl From<windows::core::Error> for CantRead {
    fn from(error: windows::core::Error) -> Self {
        let unknown = [
            WINCODEC_ERR_COMPONENTNOTFOUND,
            WINCODEC_ERR_COMPONENTINITIALIZEFAILURE,
            WINCODEC_ERR_UNKNOWNIMAGEFORMAT,
        ];
        if unknown.contains(&error.code()) {
            return Self::Unknown;
        }
        Self::Broken(error.message())
    }
}

/// A picture as it is seen: upright, and in sRGB.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Picture {
    /// How many pixels it is wide.
    pub width: u32,
    /// How many it is high.
    pub height: u32,
    /// Red, green, blue and how solid it is, from left to right and from top
    /// to bottom. The colours aren't multiplied.
    pub data: Vec<u8>,
}

/// Reads a picture, whose longest side has at most so many pixels then. This
/// may take a while.
///
/// # Errors
///
/// Says when it can't be read here, or by anybody.
pub fn read(file: &[u8], most: u32) -> Result<Picture, CantRead> {
    let stream = InMemoryRandomAccessStream::new()?;
    let writer = DataWriter::CreateDataWriter(&stream)?;
    writer.WriteBytes(file)?;
    writer.StoreAsync()?.join()?;
    // The stream would end with it otherwise.
    writer.DetachStream()?;
    stream.Seek(0)?;
    let decoder = BitmapDecoder::CreateAsync(&stream)?.join()?;
    // These are how it is stored, which may be on its side.
    let own = [decoder.PixelWidth()?, decoder.PixelHeight()?];
    let [width, height] = within(own, most);
    let how = BitmapTransform::new()?;
    how.SetScaledWidth(width)?;
    how.SetScaledHeight(height)?;
    how.SetInterpolationMode(BitmapInterpolationMode::Fant)?;
    let pixels = decoder
        .GetPixelDataTransformedAsync(
            BitmapPixelFormat::Rgba8,
            BitmapAlphaMode::Straight,
            &how,
            ExifOrientationMode::RespectExifOrientation,
            ColorManagementMode::ColorManageToSRgb,
        )?
        .join()?;
    let data = pixels.DetachPixelData()?.to_vec();
    let is_upright = decoder.OrientedPixelWidth()? == own[0];
    let [width, height] = if is_upright {
        [width, height]
    } else {
        [height, width]
    };
    let count = u64::from(width) * u64::from(height) * 4;
    if count == 0 || data.len() as u64 != count {
        return Err(CantRead::Broken("it has another size than it says".into()));
    }
    Ok(Picture {
        width,
        height,
        data,
    })
}

/// The same proportions, with no side longer than `most`.
fn within(size: [u32; 2], most: u32) -> [u32; 2] {
    let longest = size[0].max(size[1]);
    if longest <= most {
        return size;
    }
    size.map(|side| {
        let side =
            (u64::from(side) * u64::from(most) + u64::from(longest) / 2) / u64::from(longest);
        u32::try_from(side).unwrap_or(most).max(1)
    })
}

#[cfg(test)]
#[path = "pictures_tests.rs"]
mod tests;
