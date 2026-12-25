//
//  Zoba
//  card.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Draws frames on the graphics card, and fetches their pixels.
//!
//! GPUI's own renderer on Linux keeps its card to itself: it shows no textures
//! of others, and gives nobody its device. So a frame goes through memory once.
//! Drawing it on the card is still far quicker than on the processor.

use skia_safe::{
    ImageInfo, Surface,
    gpu::{self, Budgeted, SurfaceOrigin},
};
use zoba_view::Next;

use super::{
    super::{Painter, Viewport},
    vulkan::Vulkan,
};

/// How often a card may fail before the processor does its work.
const PATIENCE: usize = 2;

/// The graphics card, or nothing where frames are drawn on the processor.
pub struct Card {
    own: Option<Own>,
    find: fn() -> Option<Vulkan>,
    failed: usize,
}

struct Own {
    /// What is drawn on. It goes before the card does.
    paper: Option<(ImageInfo, Surface)>,
    vulkan: Vulkan,
}

impl Card {
    /// Looks for a graphics card.
    pub fn find() -> Self {
        Self::with(Vulkan::find)
    }

    fn with(find: fn() -> Option<Vulkan>) -> Self {
        Self {
            own: find().map(Own::of),
            find,
            failed: 0,
        }
    }

    /// Draws a frame, with blue first in its pixels. `None` when the processor
    /// has to do it.
    pub fn draw(
        &mut self,
        painter: &mut impl Painter,
        viewport: Viewport,
        info: &ImageInfo,
    ) -> Option<(Vec<u8>, Next)> {
        while let Some(own) = &mut self.own {
            if let Some(done) = own.draw(painter, viewport, info) {
                return Some(done);
            }
            // The driver was started again, or there is no memory left.
            painter.forget();
            self.own = None;
            self.failed += 1;
            if self.failed < PATIENCE {
                self.own = (self.find)().map(Own::of);
            }
            if self.own.is_none() {
                eprintln!("the graphics card stopped, so the processor draws the canvas");
            }
        }
        None
    }
}

impl Own {
    const fn of(vulkan: Vulkan) -> Self {
        Self {
            paper: None,
            vulkan,
        }
    }

    fn draw(
        &mut self,
        painter: &mut impl Painter,
        viewport: Viewport,
        info: &ImageInfo,
    ) -> Option<(Vec<u8>, Next)> {
        let skia = self.vulkan.skia();
        if self.paper.as_ref().is_none_or(|(own, _)| own != info) {
            // The old one first, so that there never are two.
            self.paper = None;
            let new = gpu::surfaces::render_target(
                skia,
                Budgeted::No,
                info,
                None,
                SurfaceOrigin::TopLeft,
                None,
                false,
                None,
            )?;
            self.paper = Some((info.clone(), new));
        }
        let (_, paper) = self.paper.as_mut()?;
        let next = painter.paint(paper.canvas(), Some(skia), viewport);
        let row = info.min_row_bytes();
        let mut pixels = vec![0; info.compute_byte_size(row)];
        // This waits for the card.
        let is_read = paper.read_pixels(info, &mut pixels, row, (0, 0));
        (is_read && !skia.abandoned()).then_some((pixels, next))
    }
}

#[cfg(test)]
#[path = "card_tests.rs"]
mod tests;
