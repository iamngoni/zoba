//
//  Zoba
//  cut.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Cuts what a picture shows out of what is behind it.
//!
//! Drawings on a plain ground are cut along their exact edges. For all other
//! pictures the system says what stands out.

use rayon::prelude::*;
use thiserror::Error;

use crate::{mask::mask, pixels::Pixels, trace::Plain};

/// Why nothing could be cut out.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum CantCut {
    /// The Mac doesn't see anything that stands out.
    #[error("nothing in the picture stands out from what is behind it")]
    Nothing,
    /// The Mac can't do that yet.
    #[error("cutting a photo out of its background takes macOS 14 or newer")]
    TooOld,
    /// The Mac couldn't do it.
    #[cfg_attr(target_os = "macos", error("the Mac couldn't cut it out: {0}"))]
    #[cfg_attr(not(target_os = "macos"), error("it couldn't be cut out: {0}"))]
    Failed(String),
    /// What it takes isn't here yet.
    #[error(
        "cutting out photos takes a file of 26 MB, which is fetched the first time. That didn't \
         work: {0}"
    )]
    Fetch(String),
    /// This system can't do it yet.
    #[error(
        "cutting a photo out of its background can't be done on this system yet. Drawings on a \
         plain ground can be cut out"
    )]
    NotHere,
}

/// Makes everything behind what a picture shows see-through. The picture
/// keeps its size.
///
/// What a drawing shows may have the colour of its ground in it, such as the
/// inside of a letter O. That is cut out too when `holes` says so, or when the
/// drawing has no other colours than one.
///
/// # Errors
///
/// Says when nothing stands out, or when the Mac can't tell.
pub fn cut_out(picture: &Pixels, holes: Option<bool>) -> Result<Pixels, CantCut> {
    let plain = Plain::of(picture);
    if let Some(plain) = plain.as_ref().filter(|plain| plain.is_drawing()) {
        return plain.cut(picture, holes).ok_or(CantCut::Nothing);
    }
    let by_the_system = match mask(picture) {
        Ok(mask) => return Ok(masked(picture, &mask)),
        Err(why) => why,
    };
    let plain = plain.and_then(|plain| plain.cut(picture, holes));
    plain.ok_or(by_the_system)
}

/// A picture that is only as solid as a mask says, from 0 to 1 for each pixel.
///
/// Along the edges some of the background is in the colours, and would be
/// seen as a rim. They get the colours next to them that are all solid.
fn masked(picture: &Pixels, mask: &[f32]) -> Pixels {
    const REACH: usize = 3;
    let (width, height) = (picture.width, picture.height);
    let mut cut = picture.clone();
    let rows = cut.data.par_chunks_mut(width * 4).enumerate();
    rows.for_each(|(y, row)| {
        for (x, pixel) in row.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let solid = mask[y * width + x].clamp(0.0, 1.0);
            if solid > 0.02 && solid < 0.98 {
                let (mut sum, mut all) = ([0.0f32; 3], 0.0);
                for ny in y.saturating_sub(REACH)..(y + REACH + 1).min(height) {
                    for nx in x.saturating_sub(REACH)..(x + REACH + 1).min(width) {
                        if mask[ny * width + nx] < 0.98 {
                            continue;
                        }
                        let apart = nx.abs_diff(x).pow(2) + ny.abs_diff(y).pow(2);
                        #[expect(clippy::cast_precision_loss, reason = "a few pixels")]
                        let weight = 1.0 / apart.max(1) as f32;
                        let near = picture.at(nx, ny);
                        for (sum, part) in sum.iter_mut().zip(near) {
                            *sum += f32::from(part) * weight;
                        }
                        all += weight;
                    }
                }
                if all > 0.0 {
                    for (part, sum) in pixel.iter_mut().zip(sum) {
                        let own = f32::from(*part);
                        *part = byte(own + (sum / all - own) * (1.0 - solid));
                    }
                }
            }
            pixel[3] = byte(f32::from(pixel[3]) * if solid < 0.02 { 0.0 } else { solid });
        }
    });
    cut
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "it is kept between 0 and 255"
)]
fn byte(value: f32) -> u8 {
    value.round().clamp(0.0, 255.0) as u8
}

#[cfg(test)]
#[path = "cut_tests.rs"]
mod tests;
