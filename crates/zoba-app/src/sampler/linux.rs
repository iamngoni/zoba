//
//  Zoba
//  linux.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Taking a colour from the screen on Linux, where the desktop does it: its
//! portal shows the magnifier, and tells what somebody pointed at.
//!
//! Not every desktop has that, so it is asked once, when Zoba starts.

use std::sync::atomic::{AtomicBool, Ordering};

use ashpd::desktop::{
    Color as Picked,
    screenshot::{ColorOptions, ScreenshotProxy},
};
use futures::{
    channel::oneshot::{Receiver, channel},
    executor::block_on,
};
use zoba_file::Color;

/// The first version of the portal that knows how to take a colour.
const SINCE: u32 = 2;

static IS_THERE: AtomicBool = AtomicBool::new(false);

/// Finds out whether this desktop can do it, on a thread of its own.
pub(crate) fn ask() {
    aside(|| {
        let portal = block_on(ScreenshotProxy::new());
        // Its version is 0 where nothing is behind it.
        let is_there = portal.is_ok_and(|own| own.version() >= SINCE);
        IS_THERE.store(is_there, Ordering::Relaxed);
    });
}

/// Whether a colour can be taken from the screen.
pub(crate) fn is_there() -> bool {
    IS_THERE.load(Ordering::Relaxed)
}

/// Lets somebody point at a colour. `None` when they would rather not.
pub(crate) fn sample() -> Receiver<Option<Color>> {
    let (tell, told) = channel();
    aside(|| {
        let picked = block_on(pick());
        // The box may be gone by now.
        tell.send(picked.as_ref().map(color).ok()).ok();
    });
    told
}

async fn pick() -> ashpd::Result<Picked> {
    let portal = ScreenshotProxy::new().await?;
    let asked = portal.pick_color(None, ColorOptions::default()).await?;
    asked.response()
}

/// The portal says how much of each there is, from nothing to all.
fn color(own: &Picked) -> Color {
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "it is between 0 and 255"
    )]
    let byte = |much: f64| (much.clamp(0.0, 1.0) * 255.0).round() as u8;
    Color::rgb(byte(own.red()), byte(own.green()), byte(own.blue()))
}

/// Does something that waits for others.
fn aside(work: impl FnOnce() + Send + 'static) {
    let own = std::thread::Builder::new().name("zoba portal".to_owned());
    if let Err(error) = own.spawn(work) {
        eprintln!("the desktop can't be asked: {error}");
    }
}

#[cfg(test)]
#[path = "linux_tests.rs"]
mod tests;
