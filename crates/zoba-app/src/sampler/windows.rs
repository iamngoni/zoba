//
//  Zoba
//  windows.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Taking a colour from anywhere on the screen, with a magnifier of our own
//! because Windows has none.

use futures::channel::oneshot::{Receiver, channel};
use zoba_file::Color;

/// Whether a colour can be taken from the screen.
pub(crate) const fn is_there() -> bool {
    true
}

/// Shows the magnifier. The colour comes once somebody has clicked, and `None`
/// when they press Escape.
pub(crate) fn sample() -> Receiver<Option<Color>> {
    let (tell, told) = channel();
    let shown = zoba_windows::pick(move |own| {
        // The box may be gone by now.
        tell.send(own.map(|[r, g, b]| Color::rgb(r, g, b))).ok();
    });
    if let Err(error) = shown {
        eprintln!("the magnifier can't be shown: {error}");
    }
    told
}
