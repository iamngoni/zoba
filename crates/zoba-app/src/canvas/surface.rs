//
//  Zoba
//  surface.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! The surface designs are drawn on.
//!
//! [`Surface`] owns an `NSView` backed by a `CAMetalLayer`, which GPUI places
//! under its own panels, and a thread that draws into that layer with Skia.
//! Drawing never runs on the main thread, so a heavy design can slow the
//! canvas but never the panels.
//!
//! The view belongs to the main thread. The layer is the only object both
//! threads touch: the drawing thread sizes it, takes its drawables and
//! presents them, which Core Animation allows from any thread.

use std::{
    ffi::c_void,
    ptr::NonNull,
    sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError},
    thread::JoinHandle,
    time::{Duration, Instant},
};

use objc2::{
    MainThreadMarker,
    rc::{Retained, autoreleasepool},
    runtime::ProtocolObject,
};
use objc2_app_kit::NSView;
use objc2_core_foundation::CGSize;
use objc2_core_graphics::{CGColorSpace, kCGColorSpaceSRGB};
use objc2_metal::{
    MTLCommandBuffer, MTLCommandQueue, MTLCreateSystemDefaultDevice, MTLDevice, MTLDrawable,
    MTLPixelFormat,
};
use objc2_quartz_core::{CAMetalDrawable, CAMetalLayer, kCAGravityTopLeft};
use skia_safe::{
    Canvas, ColorSpace, ColorType,
    gpu::{self, DirectContext, SurfaceOrigin, backend_render_targets, mtl},
};
use thiserror::Error;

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

/// What a painter wants to happen after a frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Next {
    /// Wait until something changes.
    Rest,
    /// Draw again straight away: a cache is still filling, or a shader moves.
    Again,
}

/// Draws one frame. Runs only on the drawing thread.
pub trait Painter: Send {
    /// Draws the whole canvas.
    fn paint(&mut self, canvas: &Canvas, gpu: &mut DirectContext, viewport: Viewport) -> Next;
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

/// The Metal objects the drawing thread uses.
struct Metal {
    layer: Retained<CAMetalLayer>,
    queue: Retained<ProtocolObject<dyn MTLCommandQueue>>,
    device: Retained<ProtocolObject<dyn MTLDevice>>,
}

// SAFETY: Metal devices and command queues may be used from any thread, and so
// may the parts of `CAMetalLayer` used here: its drawable size, its drawables
// and their presentation.
unsafe impl Send for Metal {}

/// A canvas view and the thread that draws it.
pub struct Surface {
    view: Retained<NSView>,
    shared: Arc<Shared>,
    thread: Option<JoinHandle<()>>,
}

impl Surface {
    /// Makes a view and starts drawing it with `painter`.
    ///
    /// # Errors
    ///
    /// Fails off the main thread, or when Metal or Skia can't start.
    pub fn new(painter: impl Painter + 'static) -> Result<Self, SurfaceError> {
        let main = MainThreadMarker::new().ok_or(SurfaceError::NotMainThread)?;
        let device = MTLCreateSystemDefaultDevice().ok_or(SurfaceError::NoDevice)?;
        let queue = device.newCommandQueue().ok_or(SurfaceError::NoQueue)?;

        let layer = CAMetalLayer::new();
        layer.setDevice(Some(&device));
        layer.setPixelFormat(MTLPixelFormat::BGRA8Unorm);
        // Skia reads the texture back for blend modes and background blur.
        layer.setFramebufferOnly(false);
        layer.setPresentsWithTransaction(false);
        // SAFETY: Both are constants the frameworks export.
        unsafe {
            layer.setContentsGravity(kCAGravityTopLeft);
            layer.setColorspace(
                CGColorSpace::with_name(Some(kCGColorSpaceSRGB)).as_deref(),
            );
        }

        let view = NSView::new(main);
        view.setWantsLayer(true);
        view.setLayer(Some(&layer));

        let shared = Arc::new(Shared {
            mail: Mutex::default(),
            wake: Condvar::new(),
        });
        let metal = Metal {
            layer,
            queue,
            device,
        };
        let thread = std::thread::Builder::new()
            .name("zoba-canvas".into())
            .spawn({
                let shared = Arc::clone(&shared);
                move || draw_until_stopped(&shared, metal, painter)
            })?;
        Ok(Self {
            view,
            shared,
            thread: Some(thread),
        })
    }

    /// The view, for `gpui::NativeView::new`, which keeps its own reference.
    #[must_use]
    pub fn view(&self) -> NonNull<c_void> {
        NonNull::from(&*self.view).cast()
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
        self.shared.lock().stop = true;
        self.shared.wake.notify_one();
        if let Some(thread) = self.thread.take() {
            // A panicked drawing thread has already reported itself.
            thread.join().ok();
        }
    }
}

fn draw_until_stopped(shared: &Shared, metal: Metal, mut painter: impl Painter) {
    // SAFETY: Both pointers come from live objects that outlive the context.
    let backend = unsafe {
        mtl::BackendContext::new(
            Retained::as_ptr(&metal.device).cast_mut().cast(),
            Retained::as_ptr(&metal.queue).cast_mut().cast(),
        )
    };
    let Some(mut skia) = gpu::direct_contexts::make_metal(&backend, None) else {
        eprintln!("{}", SurfaceError::NoContext);
        return;
    };
    let mut again = false;
    let mut drawn_size = None;
    loop {
        let viewport = {
            let mut mail = shared.lock();
            loop {
                if mail.stop {
                    return;
                }
                if let Some(viewport) = mail.viewport
                    && (mail.dirty || again)
                    && viewport.width > 0
                    && viewport.height > 0
                {
                    mail.dirty = false;
                    break viewport;
                }
                mail = shared
                    .wake
                    .wait(mail)
                    .unwrap_or_else(PoisonError::into_inner);
            }
        };
        if drawn_size != Some(viewport) {
            metal.layer.setDrawableSize(CGSize::new(
                f64::from(viewport.width),
                f64::from(viewport.height),
            ));
            metal.layer.setContentsScale(f64::from(viewport.scale));
            drawn_size = Some(viewport);
        }
        // Drawables are autoreleased, and holding on to them stalls the layer.
        let frame = autoreleasepool(|_| draw_frame(&metal, &mut skia, &mut painter, viewport));
        match frame {
            Some((next, paint)) => {
                again = next == Next::Again;
                let mut mail = shared.lock();
                mail.stats.frames += 1;
                mail.stats.last_paint = paint;
            }
            // No drawable was free in time, so try the same frame again.
            None => again = true,
        }
    }
}

fn draw_frame(
    metal: &Metal,
    skia: &mut DirectContext,
    painter: &mut impl Painter,
    viewport: Viewport,
) -> Option<(Next, Duration)> {
    let drawable = metal.layer.nextDrawable()?;
    let started = Instant::now();
    // SAFETY: The texture is alive while `drawable` is.
    let texture = unsafe {
        mtl::TextureInfo::new(Retained::as_ptr(&drawable.texture()).cast_mut().cast())
    };
    let size = (viewport.width as i32, viewport.height as i32);
    let target = backend_render_targets::make_mtl(size, &texture);
    let mut surface = gpu::surfaces::wrap_backend_render_target(
        skia,
        &target,
        SurfaceOrigin::TopLeft,
        ColorType::BGRA8888,
        ColorSpace::new_srgb(),
        None,
    )?;
    let next = painter.paint(surface.canvas(), skia, viewport);
    let flushed = skia.flush_and_submit();
    let paint = started.elapsed();
    drop(surface);
    if let Err(error) = flushed {
        eprintln!("the canvas dropped a frame: {error}");
        return None;
    }
    let commands = metal.queue.commandBuffer()?;
    let drawable: &ProtocolObject<dyn MTLDrawable> = ProtocolObject::from_ref(&*drawable);
    commands.presentDrawable(drawable);
    commands.commit();
    Some((next, paint))
}
