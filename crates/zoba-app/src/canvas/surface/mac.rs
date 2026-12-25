//
//  Zoba
//  mac.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! The surface on a Mac.
//!
//! [`Surface`] owns an `NSView` backed by a `CAMetalLayer`, which GPUI places
//! under its own panels, and a thread that draws into that layer with Skia.
//!
//! The view belongs to the main thread. The layer is the only object both
//! threads touch: the drawing thread sizes it, takes its drawables and
//! presents them, which Core Animation allows from any thread.

use std::{
    ffi::c_void,
    fmt,
    ptr::NonNull,
    sync::{Arc, Condvar, Mutex},
    thread::JoinHandle,
    time::{Duration, Instant},
};

use gpui_kit::{AnyElement, App, IntoElement as _, NativeView, Window};
use objc2::{
    MainThreadMarker,
    rc::{Retained, autoreleasepool},
    runtime::ProtocolObject,
};
use objc2_app_kit::{NSCursor, NSView};
use objc2_core_foundation::CGSize;
use objc2_core_graphics::{CGColor, CGColorSpace, kCGColorSpaceSRGB};
use objc2_metal::{
    MTLCommandBuffer, MTLCommandQueue, MTLCreateSystemDefaultDevice, MTLDevice, MTLDrawable,
    MTLPixelFormat,
};
use objc2_quartz_core::{CAMetalDrawable, CAMetalLayer, kCAGravityTopLeft};
use skia_safe::{
    ColorSpace, ColorType,
    gpu::{self, DirectContext, SurfaceOrigin, backend_render_targets, mtl},
};
use zoba_file::Color;
use zoba_view::Next;

use super::{FrameStats, Painter, Shared, SurfaceError, Viewport, wait};
use crate::look::paint;

/// Hides the Mac's pointer until this is dropped, for a pointer of our own.
#[derive(Debug)]
pub struct Hidden(());

impl Hidden {
    /// Whether the pointer can be hidden at all.
    pub const WORKS: bool = true;

    /// Hides it.
    #[must_use]
    pub fn hide() -> Self {
        NSCursor::hide();
        Self(())
    }
}

impl Drop for Hidden {
    fn drop(&mut self) {
        // The Mac counts how often it was hidden.
        NSCursor::unhide();
    }
}

/// Where a surface is seen in a window.
pub struct Pane(NativeView);

impl fmt::Debug for Pane {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Pane").finish_non_exhaustive()
    }
}

impl Pane {
    /// Puts a surface in a window.
    ///
    /// # Errors
    ///
    /// Says why the window can't show it.
    pub fn new(surface: &Surface, window: &mut Window, cx: &mut App) -> Result<Self, SurfaceError> {
        // SAFETY: The view is alive, and in no other window.
        #[expect(unsafe_code, reason = "GPUI can't know that the view is alive")]
        let view = unsafe { NativeView::new(surface.view(), window, cx) };
        let view = view.map_err(|error| SurfaceError::NoView(error.to_string()))?;
        Ok(Self(view))
    }

    /// The colour that shows before the first frame, and for a moment where
    /// the canvas has just become larger.
    pub fn set_ground(&self, surface: &Surface, ground: Color, cx: &mut App) {
        surface.set_ground(ground);
        self.0.set_background(paint(ground), cx);
    }

    /// Whether the canvas is under the window, so nothing may be painted where
    /// it is. GPUI sees to that itself here.
    #[must_use]
    pub const fn is_under(&self, _: &App) -> bool {
        false
    }

    /// What is put in the window.
    #[must_use]
    pub fn element(&self) -> AnyElement {
        self.0.clone().into_any_element()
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
    /// Makes a view and starts drawing it with the painter that `make` makes.
    ///
    /// # Errors
    ///
    /// Fails off the main thread, or when Metal or Skia can't start.
    pub fn new<P: Painter>(
        make: impl FnOnce() -> P + Send + 'static,
    ) -> Result<Self, SurfaceError> {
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
            layer.setColorspace(CGColorSpace::with_name(Some(kCGColorSpaceSRGB)).as_deref());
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
                move || draw_until_stopped(&shared, &metal, &mut make())
            })?;
        Ok(Self {
            view,
            shared,
            thread: Some(thread),
        })
    }

    /// The view, for `gpui::NativeView::new`, which keeps its own reference.
    fn view(&self) -> NonNull<c_void> {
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

    /// The colour that shows until there is a first frame. The layer would be
    /// black by itself.
    fn set_ground(&self, ground: Color) {
        if let Some(layer) = self.view.layer() {
            let [r, g, b] = [ground.r, ground.g, ground.b].map(|own| f64::from(own) / 255.0);
            layer.setBackgroundColor(Some(&CGColor::new_srgb(r, g, b, 1.0)));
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

fn draw_until_stopped(shared: &Shared, metal: &Metal, painter: &mut impl Painter) {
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
    let mut due = None;
    let mut drawn_size = None;
    while let Some(viewport) = wait(shared, due) {
        if drawn_size != Some(viewport) {
            metal.layer.setDrawableSize(CGSize::new(
                f64::from(viewport.width),
                f64::from(viewport.height),
            ));
            metal.layer.setContentsScale(f64::from(viewport.scale));
            drawn_size = Some(viewport);
        }
        // Drawables are autoreleased, and holding on to them stalls the layer.
        let frame = autoreleasepool(|_| draw_frame(metal, &mut skia, painter, viewport));
        due = match frame {
            Some((next, paint)) => {
                let mut mail = shared.lock();
                mail.stats.frames += 1;
                mail.stats.last_paint = paint;
                match next {
                    Next::Rest => None,
                    Next::Again => Some(Instant::now()),
                    Next::In(wait) => Some(Instant::now() + wait),
                }
            }
            // No drawable was free in time, so try the same frame again.
            None => Some(Instant::now()),
        };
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
    let texture =
        unsafe { mtl::TextureInfo::new(Retained::as_ptr(&drawable.texture()).cast_mut().cast()) };
    let size = (viewport.width.cast_signed(), viewport.height.cast_signed());
    let target = backend_render_targets::make_mtl(size, &texture);
    let mut surface = gpu::surfaces::wrap_backend_render_target(
        skia,
        &target,
        SurfaceOrigin::TopLeft,
        ColorType::BGRA8888,
        ColorSpace::new_srgb(),
        None,
    )?;
    let next = painter.paint(surface.canvas(), Some(skia), viewport);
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
