//
//  Zoba
//  windows.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! The surface on Windows.
//!
//! GPUI puts its panels over its window with `DirectComposition`, and nothing of
//! its own under them. So the canvas is a chain of Direct3D 12 frames on the
//! window itself, which Windows shows wherever the panels leave it clear.
//! Where that can't be, pictures are made as on other systems.

#[path = "windows/card.rs"]
mod card;
#[path = "others.rs"]
mod others;

use std::{
    env, fmt,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::{Duration, Instant},
};

use gpui_kit::{AnyElement, IntoElement as _, Styled as _, Window, canvas};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows::Win32::{Graphics::Dxgi::DXGI_ERROR_NOT_FOUND, UI::WindowsAndMessaging::ShowCursor};
use zoba_file::Color;
use zoba_view::Next;

use self::card::{Card, Cards};
pub use self::others::{Pane, Surface};
use super::{Painter, Shared, wait};

/// How often the graphics card may fail in a row before pictures are made.
const TRIES: u32 = 3;
/// How long it gets to come back, such as while its driver is replaced.
const PAUSE: Duration = Duration::from_millis(250);
/// How long to rest while nobody can see the window.
const UNSEEN: Duration = Duration::from_millis(100);

/// Hides the pointer until this is dropped, for a pointer of our own.
#[derive(Debug)]
pub struct Hidden(());

impl Hidden {
    /// Whether the pointer can be hidden at all.
    pub const WORKS: bool = true;

    /// Hides it.
    #[must_use]
    pub fn hide() -> Self {
        // SAFETY: nothing is handed over but a yes or no.
        unsafe { ShowCursor(false) };
        Self(())
    }
}

impl Drop for Hidden {
    fn drop(&mut self) {
        // Windows counts how often it was hidden.
        // SAFETY: as above.
        unsafe { ShowCursor(true) };
    }
}

/// Whether GPUI's window lets what is under it show through.
#[must_use]
pub(crate) fn is_clear() -> bool {
    // GPUI looks at the same.
    env::var("GPUI_DISABLE_DIRECT_COMPOSITION").map_or(true, |own| own != "true" && own != "1")
}

/// Where the canvas is in the window, in device pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Spot {
    /// Its corner.
    at: (i32, i32),
    /// How large the whole window is.
    window: (i32, i32),
    /// What is around it for as long as the panels haven't caught up.
    ground: Option<Color>,
}

/// The same for both threads.
#[derive(Clone, Default)]
struct Spots {
    spot: Arc<Mutex<Spot>>,
    /// Hears when it changes.
    shared: Option<Arc<Shared>>,
}

impl Spots {
    fn lock(&self) -> MutexGuard<'_, Spot> {
        self.spot.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn change(&self, how: impl FnOnce(&mut Spot)) {
        let is_other = {
            let mut own = self.lock();
            let before = *own;
            how(&mut own);
            *own != before
        };
        if let Some(shared) = self.shared.as_ref().filter(|_| is_other) {
            shared.lock().dirty = true;
            shared.wake.notify_one();
        }
    }
}

/// A way to show frames under the window.
struct Direct {
    /// The window, as Windows knows it.
    window: isize,
    cards: Cards,
    spots: Spots,
}

/// Where the window shows what is under it.
struct Lens(Spots);

impl fmt::Debug for Lens {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Lens").field(&*self.0.lock()).finish()
    }
}

/// What became of drawing with one graphics card.
enum End {
    /// Nobody wants more frames.
    Stopped,
    /// It failed, after this many frames.
    Failed(windows::core::Error, u64),
}

impl Direct {
    fn of(window: &Window, shared: &Arc<Shared>) -> Option<(Self, Lens)> {
        // Windows that tests make aren't real.
        let RawWindowHandle::Win32(own) = HasWindowHandle::window_handle(window).ok()?.as_raw()
        else {
            return None;
        };
        if !is_clear() {
            return None;
        }
        let spots = Spots {
            shared: Some(Arc::clone(shared)),
            ..Spots::default()
        };
        let direct = Self {
            window: own.hwnd.get(),
            cards: Cards::Real,
            spots: spots.clone(),
        };
        Some((direct, Lens(spots)))
    }

    /// Draws until nobody wants more frames, or until there is no graphics card
    /// to do it with. `under` is told whether there are frames under the window.
    fn draw(self, shared: &Shared, painter: &mut impl Painter, under: &mut dyn FnMut(bool)) {
        let mut failed = 0;
        while failed < TRIES {
            let end = match Card::new(self.window, self.cards) {
                Ok(mut card) => {
                    let end = self.draw_with(&mut card, shared, painter, under);
                    // What it kept is on that card.
                    painter.forget();
                    end
                }
                // There never was one, so none comes back.
                Err(error) if failed == 0 && error.code() == DXGI_ERROR_NOT_FOUND => break,
                Err(error) => End::Failed(error, 0),
            };
            let End::Failed(error, frames) = end else {
                return;
            };
            eprintln!("the canvas lost the graphics card: {error}");
            // One that worked for a while gets all its chances again.
            failed = if frames > 0 { 1 } else { failed + 1 };
            let mail = shared.lock();
            if mail.stop {
                return;
            }
            let waited = shared
                .wake
                .wait_timeout_while(mail, PAUSE, |mail| !mail.stop);
            let mut mail = waited.unwrap_or_else(PoisonError::into_inner).0;
            // Whatever was there is gone.
            mail.dirty = true;
        }
        under(false);
    }

    fn draw_with(
        &self,
        card: &mut Card,
        shared: &Shared,
        painter: &mut impl Painter,
        under: &mut dyn FnMut(bool),
    ) -> End {
        let mut due = None;
        let mut frames = 0;
        loop {
            // First, so that the frame shows what is there when it is due.
            card.wait();
            let Some(viewport) = wait(shared, due) else {
                return End::Stopped;
            };
            let started = Instant::now();
            let spot = *self.spots.lock();
            let drawn = match card.draw(painter, viewport, spot) {
                Ok(drawn) => drawn,
                Err(error) => return End::Failed(error, frames),
            };
            frames += 1;
            if frames == 1 {
                under(true);
            }
            let mut mail = shared.lock();
            mail.stats.frames += 1;
            mail.stats.last_paint = drawn.took;
            drop(mail);
            due = match drawn.next {
                Next::Rest => None,
                // Windows doesn't slow anything down that isn't seen.
                Next::Again if !drawn.is_seen => Some(started + UNSEEN),
                Next::Again => Some(started),
                Next::In(wait) => Some(Instant::now() + wait),
            };
        }
    }
}

impl Lens {
    fn set_ground(&self, ground: Color) {
        self.0.change(|own| own.ground = Some(ground));
    }

    fn element(&self) -> AnyElement {
        let spots = self.0.clone();
        let look = move |bounds: gpui_kit::Bounds<gpui_kit::Pixels>,
                         (),
                         window: &mut Window,
                         _: &mut gpui_kit::App| {
            let scale = window.scale_factor();
            #[expect(
                clippy::cast_possible_truncation,
                reason = "no screen has that many pixels"
            )]
            let pixels = |own: gpui_kit::Pixels| (f32::from(own) * scale).round() as i32;
            let size = window.viewport_size();
            spots.change(|own| {
                own.at = (pixels(bounds.origin.x), pixels(bounds.origin.y));
                own.window = (pixels(size.width), pixels(size.height));
            });
        };
        canvas(|_, _, _| (), look)
            .absolute()
            .inset_0()
            .size_full()
            .into_any_element()
    }
}

#[cfg(test)]
#[path = "windows_tests.rs"]
mod tests;
