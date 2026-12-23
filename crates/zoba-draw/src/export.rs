//
//  Zoba
//  export.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Makes pictures of layers.

use skia_safe::{
    AlphaType, Canvas, ColorSpace, ColorType, Image, ImageInfo,
    jpeg_encoder::{self, Downsample},
    png_encoder::{self, FilterFlag},
    surfaces,
    webp_encoder::{self, Compression},
};
use thiserror::Error;
use zoba_doc::{Node, Rect};
use zoba_file::Color;

use crate::{
    look::Look,
    num::{px, sk_color},
    scene::Artist,
};

/// The most pixels a side of a picture can have.
const MOST_SIDE: u32 = 16_384;

/// The most pixels a picture can have: a poster, or a gigabyte while it is
/// drawn.
const MOST_PIXELS: u64 = 268_435_456;

/// Why a picture couldn't be made.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum CantExport {
    /// It has no size.
    #[error("there is nothing to draw, because it has no width or height")]
    Empty,
    /// It would be enormous.
    #[error(
        "the picture would be {0}\u{d7}{1} pixels, and {MOST_SIDE} is the most a side can have. \
         Use a smaller scale, or export its parts"
    )]
    TooBig(u64, u64),
    /// Skia gave up.
    #[error("the picture couldn't be written as {0}")]
    Failed(&'static str),
}

/// What a picture of some layers should be like.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shot {
    /// The part of the page in it.
    pub area: Rect,
    /// How many pixels a unit takes.
    pub scale: f32,
    /// What is behind the layers. Without one, the picture is see-through.
    pub background: Option<Color>,
}

impl Shot {
    /// The box of a layer, at one pixel for each unit.
    #[must_use]
    pub fn of(node: &Node) -> Self {
        Self {
            area: node.bounds(),
            scale: 1.0,
            background: None,
        }
    }

    /// The same at a scale of its own, or at the largest there is room for.
    pub(crate) fn within(&self, scale: f32) -> Self {
        let longest = self.area.w.max(self.area.h).max(1.0);
        let across = f64::from(MOST_SIDE) / longest;
        #[expect(clippy::cast_precision_loss, reason = "a round number")]
        let whole = (MOST_PIXELS as f64 / (self.area.w * self.area.h).max(1.0)).sqrt();
        Self {
            scale: scale.min(px(across.min(whole) * 0.99)),
            ..*self
        }
    }

    /// The width and height of the picture in pixels.
    ///
    /// # Errors
    ///
    /// When it would have none, or too many.
    pub fn size(&self) -> Result<(u32, u32), CantExport> {
        // Forgives the rounding that comes with fractions of a pixel.
        let side = |length: f64| (length * f64::from(self.scale) - 0.01).ceil();
        let (w, h) = (side(self.area.w), side(self.area.h));
        if !(w >= 1.0 && h >= 1.0) {
            return Err(CantExport::Empty);
        }
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "at least 1, and too large is caught below"
        )]
        let (w, h) = (w as u64, h as u64);
        match (u32::try_from(w), u32::try_from(h)) {
            (Ok(wide), Ok(high)) if wide.max(high) <= MOST_SIDE && w * h <= MOST_PIXELS => {
                Ok((wide, high))
            }
            _ => Err(CantExport::TooBig(w, h)),
        }
    }
}

/// A kind of picture file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    /// Exact, and can be see-through.
    Png,
    /// Small, for photos. How good it looks goes from 0 to 100.
    Jpeg(u8),
    /// Smaller than either, and can be see-through. At 100 it is exact.
    Webp(u8),
}

impl Artist {
    /// Draws layers of a page into a picture.
    ///
    /// # Errors
    ///
    /// When the picture would have no pixels, or too many.
    pub fn picture(
        &mut self,
        nodes: &[&Node],
        shot: &Shot,
        look: &Look<'_>,
    ) -> Result<Image, CantExport> {
        self.image(shot, &mut |this, canvas| {
            for node in nodes {
                this.draw(canvas, node, look);
            }
        })
    }

    /// A picture of whatever is drawn.
    pub(crate) fn image(
        &mut self,
        shot: &Shot,
        draw: &mut dyn FnMut(&mut Self, &Canvas),
    ) -> Result<Image, CantExport> {
        let (w, h) = shot.size()?;
        let failed = CantExport::Failed("pixels");
        let size = (i32::try_from(w), i32::try_from(h));
        let (Ok(w), Ok(h)) = size else {
            return Err(failed);
        };
        let info = ImageInfo::new(
            (w, h),
            ColorType::N32,
            AlphaType::Premul,
            ColorSpace::new_srgb(),
        );
        let mut surface = surfaces::raster(&info, None, None).ok_or(failed)?;
        let canvas = surface.canvas();
        if let Some(color) = shot.background {
            canvas.clear(sk_color(color));
        }
        canvas.scale((shot.scale, shot.scale));
        canvas.translate((px(-shot.area.x), px(-shot.area.y)));
        draw(self, canvas);
        Ok(surface.image_snapshot())
    }
}

/// Writes a picture as a file.
///
/// # Errors
///
/// When Skia can't write it.
pub fn encode(image: &Image, format: Format) -> Result<Vec<u8>, CantExport> {
    let (data, name) = match format {
        Format::Png => {
            let mut options = png_encoder::Options::default();
            // Flat colour is most of a design, so trying harder takes three
            // times as long to save a tenth.
            options.filter_flags = FilterFlag::SUB | FilterFlag::UP;
            options.z_lib_level = 4;
            (png_encoder::encode_image(None, image, &options), "PNG")
        }
        Format::Jpeg(quality) => {
            let options = jpeg_encoder::Options {
                quality: u32::from(quality.min(100)),
                // Coloured edges stay sharp when there is room for them.
                downsample: if quality >= 90 {
                    Downsample::No
                } else {
                    Downsample::BothDirections
                },
                ..jpeg_encoder::Options::default()
            };
            (
                jpeg_encoder::encode_image(None, &on_white(image), &options),
                "JPEG",
            )
        }
        Format::Webp(quality) => {
            let options = webp_encoder::Options {
                quality: f32::from(quality.min(100)),
                compression: if quality >= 100 {
                    Compression::Lossless
                } else {
                    Compression::Lossy
                },
                ..webp_encoder::Options::default()
            };
            (webp_encoder::encode_image(None, image, &options), "WebP")
        }
    };
    data.map(|data| data.as_bytes().to_vec())
        .ok_or(CantExport::Failed(name))
}

/// The same picture on white, for files that can't be see-through.
fn on_white(image: &Image) -> Image {
    if image.is_opaque() {
        return image.clone();
    }
    let Some(mut surface) = surfaces::raster(image.image_info(), None, None) else {
        return image.clone();
    };
    let canvas = surface.canvas();
    canvas.clear(sk_color(Color::WHITE));
    canvas.draw_image(image, (0, 0), None);
    surface.image_snapshot()
}

#[cfg(test)]
#[path = "export_tests.rs"]
mod tests;
