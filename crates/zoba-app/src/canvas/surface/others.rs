//
//  Zoba
//  others.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! The surface where GPUI has no place for a view of the system's own.
//!
//! The drawing thread draws pictures that nobody sees, and the window shows the
//! latest one that is done. Only that one is ever in GPUI's memory.
//!
//! Where the system can show frames under the window by itself, that is what
//! [`Direct`] does, and the pictures are for when it can't.

use std::{
    fmt,
    sync::{
        Arc, Condvar, Mutex, PoisonError,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread::JoinHandle,
    time::Instant,
};

use futures::{
    StreamExt as _,
    channel::mpsc::{Receiver, Sender, channel},
};
use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render,
    RenderImage, Styled as _, Window, div, img,
};
use skia_safe::{AlphaType, ColorSpace, ColorType, ImageInfo, surfaces};
use zoba_file::Color;
use zoba_view::Next;

use super::{
    super::{FrameStats, Painter, Shared, SurfaceError, Viewport, wait},
    Direct, Lens,
};
use crate::{look::paint, picture::from_pixels};

/// A frame that is done: its pixels, with blue first.
struct Frame {
    pixels: Vec<u8>,
    size: (u32, u32),
}

/// Where the drawing thread leaves the latest frame for the window.
#[derive(Default)]
struct Slot {
    frame: Mutex<Option<Frame>>,
    /// Whether frames are under the window now, so that it has to be clear.
    is_under: AtomicBool,
}

impl Slot {
    fn put(&self, frame: Frame) {
        *self.frame.lock().unwrap_or_else(PoisonError::into_inner) = Some(frame);
    }

    fn take(&self) -> Option<Frame> {
        let mut own = self.frame.lock().unwrap_or_else(PoisonError::into_inner);
        own.take()
    }
}

/// A canvas and the thread that draws it.
pub struct Surface {
    shared: Arc<Shared>,
    slot: Arc<Slot>,
    /// Hears of every frame. The window takes this.
    news: Mutex<Option<Receiver<()>>>,
    /// Tells the thread how it can show frames, once there is a window.
    place: Option<mpsc::Sender<Option<Direct>>>,
    thread: Option<JoinHandle<()>>,
}

impl fmt::Debug for Surface {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Surface").finish_non_exhaustive()
    }
}

impl Surface {
    /// Starts drawing with the painter that `make` makes.
    ///
    /// # Errors
    ///
    /// Fails when there can't be another thread.
    pub fn new<P: Painter>(
        make: impl FnOnce() -> P + Send + 'static,
    ) -> Result<Self, SurfaceError> {
        let shared = Arc::new(Shared {
            mail: Mutex::default(),
            wake: Condvar::new(),
        });
        let slot = Arc::<Slot>::default();
        // One is enough to know that there is something new.
        let (tell, news) = channel(1);
        let (place, placed) = mpsc::channel::<Option<Direct>>();
        let thread = std::thread::Builder::new()
            .name("zoba-canvas".into())
            .spawn({
                let (shared, slot) = (Arc::clone(&shared), Arc::clone(&slot));
                move || {
                    let mut painter = make();
                    let direct: Option<Direct> = placed.recv().ok().flatten();
                    if let Some(direct) = direct {
                        let mut tell = tell.clone();
                        let mut under = |is_under| {
                            slot.is_under.store(is_under, Ordering::SeqCst);
                            tell.try_send(()).ok();
                        };
                        direct.draw(&shared, &mut painter, &mut under);
                    }
                    draw_until_stopped(&shared, &slot, tell, &mut painter);
                }
            })?;
        Ok(Self {
            shared,
            slot,
            news: Mutex::new(Some(news)),
            place: Some(place),
            thread: Some(thread),
        })
    }

    /// Tells the drawing thread how big the canvas is.
    pub fn resize(&self, viewport: Viewport) {
        let mut mail = self.shared.lock();
        if mail.viewport != Some(viewport) {
            mail.viewport = Some(viewport);
            mail.dirty = true;
            self.shared.wake.notify_one();
        }
    }

    /// Asks for a new frame.
    pub fn redraw(&self) {
        self.shared.lock().dirty = true;
        self.shared.wake.notify_one();
    }

    /// How the last frames went.
    #[must_use]
    pub fn stats(&self) -> FrameStats {
        self.shared.lock().stats
    }
}

impl Drop for Surface {
    fn drop(&mut self) {
        // It may still wait for a window.
        drop(self.place.take());
        self.shared.lock().stop = true;
        self.shared.wake.notify_one();
        if let Some(thread) = self.thread.take() {
            // A panicked drawing thread has already reported itself.
            thread.join().ok();
        }
    }
}

fn draw_until_stopped(
    shared: &Shared,
    slot: &Slot,
    mut tell: Sender<()>,
    painter: &mut impl Painter,
) {
    // On Windows the card draws right under the window, or not at all.
    #[cfg(target_os = "linux")]
    let mut card = super::Card::find();
    let mut due = None;
    while let Some(viewport) = wait(shared, due) {
        let started = Instant::now();
        let info = layout(viewport);
        #[cfg(target_os = "linux")]
        let drawn = card
            .draw(painter, viewport, &info)
            .or_else(|| draw_frame(painter, viewport, &info));
        #[cfg(windows)]
        let drawn = draw_frame(painter, viewport, &info);
        let Some((pixels, next)) = drawn else {
            eprintln!("the canvas dropped a frame");
            due = None;
            continue;
        };
        slot.put(Frame {
            pixels,
            size: (viewport.width, viewport.height),
        });
        // When it is full, the window knows already.
        tell.try_send(()).ok();
        let mut mail = shared.lock();
        mail.stats.frames += 1;
        mail.stats.last_paint = started.elapsed();
        due = match next {
            Next::Rest => None,
            Next::Again => Some(Instant::now()),
            Next::In(wait) => Some(Instant::now() + wait),
        };
    }
}

/// How the pixels of a frame are laid out.
fn layout(viewport: Viewport) -> ImageInfo {
    let size = (viewport.width.cast_signed(), viewport.height.cast_signed());
    let color = ColorSpace::new_srgb();
    ImageInfo::new(size, ColorType::BGRA8888, AlphaType::Premul, color)
}

/// Draws the pixels of one frame, on the processor.
fn draw_frame(
    painter: &mut impl Painter,
    viewport: Viewport,
    info: &ImageInfo,
) -> Option<(Vec<u8>, Next)> {
    let row = info.min_row_bytes();
    let mut pixels = vec![0; info.compute_byte_size(row)];
    let mut surface = surfaces::wrap_pixels(info, &mut pixels, row, None)?;
    let next = painter.paint(surface.canvas(), None, viewport);
    drop(surface);
    Some((pixels, next))
}

/// Where a surface is seen in a window.
#[derive(Debug)]
pub struct Pane(Entity<Glass>);

impl Pane {
    /// Puts a surface in a window.
    ///
    /// # Errors
    ///
    /// Says why the window can't show it.
    pub fn new(surface: &Surface, window: &mut Window, cx: &mut App) -> Result<Self, SurfaceError> {
        let mut news = surface.news.lock().unwrap_or_else(PoisonError::into_inner);
        let mut news = news
            .take()
            .ok_or_else(|| SurfaceError::NoView("another window has it".to_owned()))?;
        let slot = Arc::clone(&surface.slot);
        let (direct, lens) = Direct::of(window, &surface.shared).unzip();
        if let Some(place) = &surface.place {
            // When the thread is gone, it has said why.
            place.send(direct).ok();
        }
        let glass = cx.new(|cx| {
            cx.on_release_in(window, |glass: &mut Glass, window, cx| {
                if let Some(image) = glass.image.take() {
                    cx.drop_image(image, Some(window));
                }
            })
            .detach();
            cx.spawn_in(window, async move |own, cx| {
                while news.next().await.is_some() {
                    let show = own.update_in(cx, |glass: &mut Glass, window, cx| {
                        glass.show(&slot, window, cx);
                    });
                    if show.is_err() {
                        return;
                    }
                }
            })
            .detach();
            Glass {
                image: None,
                ground: None,
                is_under: false,
                lens,
            }
        });
        Ok(Self(glass))
    }

    /// The colour that shows before the first frame, and for a moment where
    /// the canvas has just become larger.
    pub fn set_ground(&self, _: &Surface, ground: Color, cx: &mut App) {
        self.0.update(cx, |glass, cx| {
            glass.ground = Some(ground);
            if let Some(lens) = &glass.lens {
                lens.set_ground(ground);
            }
            cx.notify();
        });
    }

    /// Whether the canvas is under the window, so nothing may be painted where
    /// it is.
    #[must_use]
    pub fn is_under(&self, cx: &App) -> bool {
        self.0.read(cx).is_under
    }

    /// What is put in the window.
    #[must_use]
    pub fn element(&self) -> AnyElement {
        self.0.clone().into_any_element()
    }
}

/// Shows the latest frame.
#[derive(Debug)]
struct Glass {
    image: Option<Arc<RenderImage>>,
    ground: Option<Color>,
    is_under: bool,
    /// Knows where the window shows what is under it.
    lens: Option<Lens>,
}

impl Glass {
    fn show(&mut self, slot: &Slot, window: &mut Window, cx: &mut Context<Self>) {
        let is_under = slot.is_under.load(Ordering::SeqCst);
        if self.is_under != is_under {
            self.is_under = is_under;
            // Whatever is around this has to be clear as well, or not any more.
            window.refresh();
        }
        let Some(Frame { pixels, size }) = slot.take() else {
            return;
        };
        let new = from_pixels(pixels, size.0, size.1);
        // GPUI keeps every picture until it is told that nobody needs it.
        if let Some(old) = std::mem::replace(&mut self.image, new) {
            cx.drop_image(old, Some(window));
        }
        cx.notify();
    }
}

impl Render for Glass {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let own = div()
            .size_full()
            .children(self.lens.as_ref().map(Lens::element));
        if self.is_under {
            return own;
        }
        let own = own.children(
            self.image
                .clone()
                .map(|image| img(image).size_full().into_any_element()),
        );
        match self.ground {
            Some(ground) => own.bg(paint(ground)),
            None => own,
        }
    }
}
