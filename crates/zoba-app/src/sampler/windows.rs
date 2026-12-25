//
//  Zoba
//  windows.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Taking a colour from the screen on Windows, which Zoba can't do yet.

use futures::channel::oneshot::{Receiver, channel};
use zoba_file::Color;

/// Whether a colour can be taken from the screen.
pub(crate) const fn is_there() -> bool {
    false
}

/// Lets somebody point at a colour. Nothing ever comes.
pub(crate) fn sample() -> Receiver<Option<Color>> {
    channel().1
}
