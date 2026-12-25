//
//  Zoba
//  surface.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! The surface designs are drawn on.
//!
//! [`Surface`] owns a thread that draws with Skia. Drawing never runs on the
//! main thread, so a heavy design can slow the canvas but never the panels.
//! [`Pane`] is the place in the window where that is seen.
//!
//! How a frame gets from one to the other is up to each system.

#[cfg_attr(target_os = "macos", path = "surface/mac.rs")]
#[cfg_attr(target_os = "linux", path = "surface/linux.rs")]
#[cfg_attr(windows, path = "surface/windows.rs")]
mod system;

use std::{
    sync::{Condvar, Mutex, MutexGuard, PoisonError},
    time::{Duration, Instant},
};

use skia_safe::{Canvas, gpu::DirectContext};
use thiserror::Error;
use zoba_view::Next;

#[cfg(windows)]
pub(crate) use self::system::is_clear;
pub use self::system::{Hidden, Pane, Surface};

/// Why a drawing surface could not be made.
#[derive(Debug, Error)]
pub enum SurfaceError {
    /// A view can only be made on the main thread.
    #[error("the canvas has to be created on the main thread")]
    NotMainThread,
    /// This Mac has no Metal device, which no supported Mac lacks.
    #[error("this Mac has no Metal graphics device")]
    NoDevice,
    /// Metal refused a command queue.
    #[error("Metal could not start a command queue")]
    NoQueue,
    /// Skia refused the Metal device.
    #[error("Skia could not start on this Mac's graphics device")]
    NoContext,
    /// The window can't hold the view.
    #[error("the window can't show the canvas: {0}")]
    NoView(String),
    /// Nothing here can draw.
    #[error("nothing on this system can draw the canvas: {0}")]
    NotHere(String),
    /// The drawing thread could not be started.
    #[error("the drawing thread could not start: {0}")]
    Thread(#[from] std::io::Error),
}

/// The size of the canvas, in device pixels, and how many of them make a point.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Viewport {
    /// Width in device pixels.
    pub width: u32,
    /// Height in device pixels.
    pub height: u32,
    /// Device pixels per point.
    pub scale: f32,
}

/// Draws one frame. It is made on the drawing thread and never leaves it.
pub trait Painter {
    /// Draws the whole canvas, and says when it wants to do so again. There is
    /// no `gpu` where the processor does the work.
    fn paint(
        &mut self,
        canvas: &Canvas,
        gpu: Option<&mut DirectContext>,
        viewport: Viewport,
    ) -> Next;

    /// Lets go of everything that was made on a graphics card, because the next
    /// frame is drawn by another one.
    fn forget(&mut self) {}
}

/// How long the latest frames took.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FrameStats {
    /// Frames shown since the surface was made.
    pub frames: u64,
    /// Time the last frame spent drawing, before it waited for the display.
    pub last_paint: Duration,
}

#[derive(Default)]
struct Mail {
    viewport: Option<Viewport>,
    dirty: bool,
    stop: bool,
    stats: FrameStats,
}

struct Shared {
    mail: Mutex<Mail>,
    wake: Condvar,
}

impl Shared {
    /// The mail holds plain values, so a panic elsewhere can't leave it half written.
    fn lock(&self) -> MutexGuard<'_, Mail> {
        self.mail.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Waits until there is something to draw. `None` when there never will be.
fn wait(shared: &Shared, due: Option<Instant>) -> Option<Viewport> {
    let mut mail = shared.lock();
    loop {
        if mail.stop {
            return None;
        }
        let left = due.map(|due| due.saturating_duration_since(Instant::now()));
        let shown = mail
            .viewport
            .filter(|viewport| viewport.width > 0 && viewport.height > 0);
        if let Some(viewport) = shown
            && (mail.dirty || left.is_some_and(|left| left.is_zero()))
        {
            mail.dirty = false;
            return Some(viewport);
        }
        mail = match left.filter(|_| shown.is_some()) {
            Some(left) => {
                let waited = shared.wake.wait_timeout(mail, left);
                waited.unwrap_or_else(PoisonError::into_inner).0
            }
            None => shared
                .wake
                .wait(mail)
                .unwrap_or_else(PoisonError::into_inner),
        };
    }
}
