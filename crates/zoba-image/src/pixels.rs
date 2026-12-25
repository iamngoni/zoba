//
//  Zoba
//  pixels.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Pictures as the pixels they have.

use skia_safe::{
    AlphaType, Codec, ColorSpace, ColorType, CubicResampler, Data, ISize, Image, ImageInfo,
    codec::EncodedOrigin, image::CachingHint, images, images::raster_from_data,
};
use zoba_draw::{Format, encode};

use crate::take::{CantTake, take_in};

/// The pixels of a picture.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pixels {
    /// How many there are across.
    pub width: usize,
    /// How many there are down.
    pub height: usize,
    /// Red, green, blue and how solid it is, for each. The colours are as they
    /// would be if the pixel were solid.
    pub data: Vec<u8>,
}

impl Pixels {
    /// Pixels that are all see-through.
    #[must_use]
    pub fn clear(width: usize, height: usize) -> Self {
        Self {
            width,
            height,
            data: vec![0; width * height * 4],
        }
    }

    /// Reads a picture file of any kind the Mac can read.
    ///
    /// # Errors
    ///
    /// Says when it isn't a picture.
    pub fn read(file: &[u8]) -> Result<Self, CantTake> {
        if let Some(image) = open(file) {
            return Self::of(&image);
        }
        let other = take_in(file.to_vec())?;
        Self::of(&open(&other).ok_or(CantTake::Unknown)?)
    }

    /// The pixels of a picture Skia has.
    ///
    /// # Errors
    ///
    /// Says when Skia can't read it.
    pub fn of(image: &Image) -> Result<Self, CantTake> {
        let (Ok(width), Ok(height)) = (
            usize::try_from(image.width()),
            usize::try_from(image.height()),
        ) else {
            return Err(CantTake::Unknown);
        };
        let mut pixels = Self::clear(width, height);
        let info = info(image.dimensions());
        if width * height == 0
            || !image.read_pixels(
                &info,
                &mut pixels.data,
                width * 4,
                (0, 0),
                CachingHint::Disallow,
            )
        {
            return Err(CantTake::Unknown);
        }
        Ok(pixels)
    }

    /// The colour of one.
    ///
    /// # Panics
    ///
    /// When there is no such pixel.
    #[must_use]
    pub fn at(&self, x: usize, y: usize) -> [u8; 4] {
        self.data.as_chunks::<4>().0[y * self.width + x]
    }

    /// Whether there is nothing to be seen in it.
    #[must_use]
    pub fn is_clear(&self) -> bool {
        let (all, _) = self.data.as_chunks::<4>();
        all.iter().all(|own| own[3] < 4)
    }

    /// Whether anything can be seen through any of it.
    #[must_use]
    pub fn is_see_through(&self) -> bool {
        self.data
            .as_chunks::<4>()
            .0
            .iter()
            .any(|pixel| pixel[3] < 250)
    }

    /// The same as Skia has it.
    #[must_use]
    pub fn image(&self) -> Option<Image> {
        let size = ISize::new(
            i32::try_from(self.width).ok()?,
            i32::try_from(self.height).ok()?,
        );
        raster_from_data(&info(size), Data::new_copy(&self.data), self.width * 4)
    }

    /// The same with no side longer than some pixels.
    #[must_use]
    pub fn within(self, most: usize) -> Self {
        let longest = self.width.max(self.height);
        if longest <= most {
            return self;
        }
        let side = |length: usize| (length * most).div_ceil(longest).max(1);
        let (width, height) = (side(self.width), side(self.height));
        self.sized(width, height)
    }

    /// The same in another size.
    #[must_use]
    pub fn sized(self, width: usize, height: usize) -> Self {
        let size = |side: usize| i32::try_from(side).unwrap_or(i32::MAX);
        let made = self.image().and_then(|image| {
            let info = info(ISize::new(size(width), size(height)));
            let is_smaller = width < self.width;
            let sampling = if is_smaller {
                skia_safe::SamplingOptions::new(
                    skia_safe::FilterMode::Linear,
                    skia_safe::MipmapMode::Linear,
                )
            } else {
                CubicResampler::mitchell().into()
            };
            image.make_scaled(&info, sampling)
        });
        match made.map(|image| Self::of(&image)) {
            Some(Ok(pixels)) => pixels,
            _ => self,
        }
    }

    /// A part of it. What sticks out of the picture is left out.
    #[must_use]
    pub fn part(&self, x: usize, y: usize, width: usize, height: usize) -> Self {
        let width = width.min(self.width.saturating_sub(x));
        let height = height.min(self.height.saturating_sub(y));
        let mut data = Vec::with_capacity(width * height * 4);
        for row in y..y + height {
            let start = (row * self.width + x) * 4;
            data.extend_from_slice(&self.data[start..start + width * 4]);
        }
        Self {
            width,
            height,
            data,
        }
    }

    /// Writes a file.
    ///
    /// # Errors
    ///
    /// Says when it has no pixels.
    pub fn file(&self, format: Format) -> Result<Vec<u8>, CantTake> {
        let image = self.image().ok_or(CantTake::Unknown)?;
        encode(&image, format).map_err(|_| CantTake::Unknown)
    }
}

/// A picture file that Skia can read. It knows which way up a photo was taken.
fn open(file: &[u8]) -> Option<Image> {
    // Never ask for a kind of alpha here. The binding hands Skia a pointer to
    // something that is gone by then, which only goes well in debug builds.
    let image = images::deferred_from_encoded_data(Data::new_copy(file), None)?;
    if image.is_opaque() {
        return Some(image);
    }
    exact(file).or(Some(image))
}

/// A see-through picture with the very colours that were written. Skia rounds
/// them otherwise.
fn exact(file: &[u8]) -> Option<Image> {
    let mut codec = Codec::from_data(Data::new_copy(file))?;
    let is_upright = codec.origin() == EncodedOrigin::TopLeft;
    let info = info(codec.dimensions());
    is_upright.then(|| codec.get_image(info, None).ok())?
}

fn info(size: ISize) -> ImageInfo {
    ImageInfo::new(
        size,
        ColorType::RGBA8888,
        AlphaType::Unpremul,
        ColorSpace::new_srgb(),
    )
}

#[cfg(test)]
#[path = "pixels_tests.rs"]
mod tests;
