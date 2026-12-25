//
//  Zoba
//  see.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Pictures of a page for an agent to look at.

use serde_json::Value as Json;
use skia_safe::{IRect, Image, image::CachingHint};
use zoba_draw::opened;
use zoba_web::{Page, Part};

use super::steps::{near, said};
use crate::{
    Reply,
    args::{Answer, Args, short},
    camera::packed,
};

/// The most pixels a side of a picture has that an agent sees as it is.
const LONGEST: f64 = 1_568.0;

/// How many pixels a unit gets where there is room, the best first. Those in
/// between would only make it harder to tell where something is.
const DENSITIES: [f64; 3] = [2.0, 1.5, 1.0];

/// Something high is shown in parts when it would be smaller than this in one
/// picture.
const LEGIBLE: f64 = 0.75;

/// How wide those parts are at most.
const WIDE: f64 = 1_200.0;

/// How high each is.
const HIGH: f64 = 1_500.0;

/// The most parts.
const PARTS: f64 = 6.0;

/// What of a page to show.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Show {
    Nothing,
    /// What is seen just now.
    Seen,
    /// All of it, from top to bottom.
    All,
    /// Something on it.
    Of(String),
}

impl Show {
    pub fn take(args: &mut Args) -> Answer<Option<Self>> {
        let own = match args.take(&["show", "screenshot", "look"]) {
            None => return Ok(None),
            Some(Json::Bool(false)) => Self::Nothing,
            Some(Json::Bool(true)) => Self::Seen,
            Some(Json::String(words)) => match words.trim() {
                "" | "false" | "none" | "nothing" => Self::Nothing,
                "seen" | "true" | "viewport" | "window" | "screen" => Self::Seen,
                "all" | "page" | "full" | "whole" | "full-page" | "fullPage" => Self::All,
                _ => Self::Of(words),
            },
            Some(other) => {
                return Err(format!(
                    "`show` is \"seen\", \"all\", false, or something on the page, not {}",
                    short(&other)
                ));
            }
        };
        Ok(Some(own))
    }

    /// Which part of the page that is, if any.
    pub fn part(&self) -> Option<Part<'_>> {
        match self {
            Self::Nothing => None,
            Self::Seen => Some(Part::Seen),
            Self::All => Some(Part::All),
            Self::Of(what) => Some(Part::Of(what)),
        }
    }

    /// Puts pictures of it in a reply.
    pub fn put(&self, page: &Page, reply: &mut Reply) -> Answer<()> {
        let Some(part) = self.part() else {
            return Ok(());
        };
        let screen = page.screen();
        let (name, (w, h)) = match self {
            Self::Nothing => return Ok(()),
            Self::Seen => {
                let size = (f64::from(screen.w), f64::from(screen.h));
                ("What is seen".to_owned(), size)
            }
            Self::All => ("All of the page".to_owned(), page.size().map_err(said)?),
            Self::Of(what) => {
                let found = page.find(what, true).map_err(said)?;
                (found.name, (found.area.w, found.area.h))
            }
        };
        let (density, count) = cut_up((w, h));
        let taken = page.picture_at(part, density).map_err(said)?;
        let image = opened(&taken.file);
        // Its parts would each have to be read again otherwise.
        let image = image.and_then(|own| own.make_raster_image(None, CachingHint::Disallow));
        let image = image.ok_or("the browser gave a picture that can't be read")?;
        let size = format!("{}×{}", near(taken.area.w), near(taken.area.h));
        let sharp = match near(density * 10.0) / 10.0 {
            own if own.to_bits() == 1.0_f64.to_bits() => "1 pixel to a unit".to_owned(),
            own => format!("{own} pixels to a unit"),
        };
        reply.say(&if count > 1 {
            format!("{name}, {size}, in {count} parts from top to bottom, {sharp}:")
        } else {
            format!("{name}, {size}, {sharp}:")
        });
        for part in parts(&image, count) {
            let part = part.ok_or("the picture can't be cut into parts")?;
            let (data, mime) = packed(&part, false)?;
            let side = |own: i32| u32::try_from(own).unwrap_or_default();
            reply.picture(data, mime, (side(part.width()), side(part.height())));
        }
        Ok(())
    }
}

/// How many pixels a unit gets for something of a size, and into how many
/// parts its picture is cut.
fn cut_up((w, h): (f64, f64)) -> (f64, i32) {
    let whole = LONGEST / w.max(h).max(1.0);
    if whole >= LEGIBLE || h <= w {
        let best = DENSITIES.into_iter().find(|own| *own <= whole);
        return (best.unwrap_or(whole), 1);
    }
    let density = (WIDE / w).min(PARTS * HIGH / h).min(1.0);
    #[expect(clippy::cast_possible_truncation, reason = "from 1 to 6")]
    let count = (h * density / HIGH - 0.01).ceil().clamp(1.0, PARTS) as i32;
    (density, count)
}

/// A picture in so many parts, from top to bottom.
fn parts(image: &Image, count: i32) -> impl Iterator<Item = Option<Image>> {
    let (w, h) = (image.width(), image.height());
    let high = (h + count - 1) / count.max(1);
    (0..count.max(1)).map(move |nth| {
        let top = nth * high;
        let part = IRect::from_xywh(0, top, w, high.min(h - top));
        if part.width() == w && part.height() == h {
            return Some(image.clone());
        }
        image.make_subset(None, part, skia_safe::image::RequiredProperties::default())
    })
}

#[cfg(test)]
#[path = "see_tests.rs"]
mod tests;
