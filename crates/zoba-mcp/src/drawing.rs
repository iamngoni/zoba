//
//  Zoba
//  drawing.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Turns SVGs into layers for designs.

use std::time::{Duration, Instant};

use zoba_image::{CantTake, Drawing, layers_of};

use crate::Desk;

/// How long to wait for the fonts of a drawing's words.
const PATIENCE: Duration = Duration::from_secs(10);

impl Desk {
    /// An SVG as layers, as large as it says it is or as large as fits into a
    /// `room`. Where its words go depends on their fonts, so it waits for
    /// those.
    ///
    /// # Errors
    ///
    /// Says what is wrong with the SVG.
    pub fn drawing(&self, svg: &[u8], room: Option<(f64, f64)>) -> Result<Drawing, CantTake> {
        let fonts = &self.studio().stock().fonts;
        let until = Instant::now() + PATIENCE;
        loop {
            let before = fonts.version();
            let drawing = self.studio().draw(|artist| layers_of(svg, room, artist))?;
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Ok(drawing);
            }
            if fonts.is_coming(drawing.families()) {
                fonts.wait_past(before, left);
            } else if fonts.version() == before {
                return Ok(drawing);
            }
        }
    }
}

#[cfg(test)]
#[path = "drawing_tests.rs"]
mod tests;
