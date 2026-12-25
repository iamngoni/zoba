//
//  Zoba
//  mac.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Taking a colour from anywhere on the screen, with the Mac's own magnifier.
//! It needs no permission, because Zoba sees only the colour.

use std::cell::Cell;

use block2::RcBlock;
use futures::channel::oneshot::{Receiver, channel};
use objc2_app_kit::{NSColor, NSColorSampler, NSColorSpace};
use zoba_file::Color;

/// The colour in the space that designs are in.
fn color_of(color: &NSColor) -> Option<Color> {
    let own = color.colorUsingColorSpace(&NSColorSpace::sRGBColorSpace())?;
    let byte = |part: f64| {
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "kept between 0 and 255 first"
        )]
        let byte = (part * 255.0).round().clamp(0.0, 255.0) as u8;
        byte
    };
    Some(Color::rgb(
        byte(own.redComponent()),
        byte(own.greenComponent()),
        byte(own.blueComponent()),
    ))
}

/// Whether a colour can be taken from the screen.
pub(crate) const fn is_there() -> bool {
    true
}

/// Shows the magnifier. The colour comes once somebody has clicked, and `None`
/// when they press Escape.
pub(crate) fn sample() -> Receiver<Option<Color>> {
    let (tell, told) = channel();
    let tell = Cell::new(Some(tell));
    let hear = RcBlock::new(move |color: *mut NSColor| {
        // SAFETY: the sampler gives a colour that lives as long as this call,
        // or nothing.
        let color = unsafe { color.as_ref() }.and_then(color_of);
        if let Some(tell) = tell.take() {
            // The box may be gone by now.
            tell.send(color).ok();
        }
    });
    // SAFETY: this is the main thread, as everything that windows do is. The
    // sampler keeps itself and the block until somebody is done.
    unsafe { NSColorSampler::new().showSamplerWithSelectionHandler(&hear) };
    told
}

#[cfg(test)]
#[path = "mac_tests.rs"]
mod tests;
