//
//  Zoba
//  card.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Frames that Skia draws with Direct3D 12 and Windows shows in a window.
//!
//! The frames are larger than the window and change their size seldom, so
//! nothing flickers while somebody makes the window larger: there is more
//! ground under it already.

use std::{
    os::windows::io::{AsRawHandle as _, FromRawHandle as _, OwnedHandle},
    time::{Duration, Instant},
};

use skia_safe::{
    AlphaType, BlendMode, ColorSpace, ColorType, ImageInfo, Paint, SamplingOptions, Surface,
    gpu::{self, Budgeted, DirectContext, FlushInfo, Protected, SurfaceOrigin, d3d},
    surfaces::BackendSurfaceAccess,
};
use windows::{
    Win32::{
        Foundation::{DXGI_STATUS_OCCLUDED, E_FAIL, HANDLE, HWND},
        Graphics::{
            Direct3D::D3D_FEATURE_LEVEL_11_0,
            Direct3D12::{
                D3D12_COMMAND_LIST_TYPE_DIRECT, D3D12_COMMAND_QUEUE_DESC, D3D12CreateDevice,
                ID3D12CommandQueue, ID3D12Device, ID3D12Resource,
            },
            Dxgi::{
                Common::{DXGI_ALPHA_MODE_IGNORE, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC},
                CreateDXGIFactory2, DXGI_ADAPTER_FLAG_SOFTWARE, DXGI_CREATE_FACTORY_FLAGS,
                DXGI_ERROR_NOT_FOUND, DXGI_GPU_PREFERENCE_UNSPECIFIED, DXGI_MWA_NO_ALT_ENTER,
                DXGI_MWA_NO_WINDOW_CHANGES, DXGI_PRESENT, DXGI_SCALING_NONE, DXGI_SWAP_CHAIN_DESC1,
                DXGI_SWAP_CHAIN_FLAG_FRAME_LATENCY_WAITABLE_OBJECT, DXGI_SWAP_EFFECT_FLIP_DISCARD,
                DXGI_USAGE_RENDER_TARGET_OUTPUT, IDXGIAdapter1, IDXGIFactory6, IDXGISwapChain3,
            },
        },
        System::Threading::WaitForSingleObject,
    },
    core::{Error, Interface as _, Result},
};
use zoba_view::Next;

use super::Spot;
use crate::canvas::surface::{Painter, Viewport};

/// How many frames there are at once: one to see, one to come, one to draw.
const FRAMES: u32 = 3;
/// Sizes of frames are multiples of this.
const STEP: i32 = 256;
/// How much larger than the window a frame is at least.
const ROOM: i32 = 128;
/// How long to wait for the screen, in milliseconds. It is asleep if that takes
/// any longer.
const SCREEN: u32 = 200;

/// What came of a frame.
pub(super) struct Drawn {
    pub next: Next,
    /// How long it took, without the wait for the screen.
    pub took: Duration,
    /// Whether anybody can see it.
    pub is_seen: bool,
}

/// A graphics card, and the frames it draws for a window. All of it stays on
/// one thread.
pub(super) struct Card {
    skia: DirectContext,
    /// The canvas by itself. What draws it needs it to start at its own
    /// corner.
    board: Option<Surface>,
    /// How large the frames are.
    size: (i32, i32),
    /// Is there when another frame may be drawn.
    ready: OwnedHandle,
    chain: IDXGISwapChain3,
    device: ID3D12Device,
}

/// What may draw.
#[derive(Clone, Copy, Debug)]
pub(super) enum Cards {
    /// Only a graphics card. Windows can have the processor play one, but that
    /// has crashed on its own threads, which would be the end of Zoba. Skia
    /// draws just as well on the processor by itself.
    Real,
    /// The processor too, because machines that only test have nothing else.
    #[cfg(test)]
    Played,
}

/// The graphics card that draws the screen. Without one, this is
/// `DXGI_ERROR_NOT_FOUND`.
fn adapter(factory: &IDXGIFactory6, cards: Cards) -> Result<(IDXGIAdapter1, ID3D12Device)> {
    // SAFETY: these only look, and what they give counts who has it.
    let all = (0..).map_while(|at| unsafe {
        factory
            .EnumAdapterByGpuPreference::<IDXGIAdapter1>(at, DXGI_GPU_PREFERENCE_UNSPECIFIED)
            .ok()
    });
    let mut real = all.filter(|own| {
        // SAFETY: as above.
        let told = unsafe { own.GetDesc1() };
        told.is_ok_and(|told| told.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0.cast_unsigned() == 0)
    });
    if let Some(found) = real.find_map(|own| Some((own.clone(), device(&own).ok()?))) {
        return Ok(found);
    }
    match cards {
        Cards::Real => Err(DXGI_ERROR_NOT_FOUND.into()),
        #[cfg(test)]
        Cards::Played => {
            // SAFETY: as above.
            let own: IDXGIAdapter1 = unsafe { factory.EnumWarpAdapter() }?;
            let device = device(&own)?;
            Ok((own, device))
        }
    }
}

fn device(adapter: &IDXGIAdapter1) -> Result<ID3D12Device> {
    let mut device = None;
    // SAFETY: `device` is there to be written to.
    unsafe { D3D12CreateDevice(adapter, D3D_FEATURE_LEVEL_11_0, &raw mut device) }?;
    device.ok_or_else(|| Error::from_hresult(E_FAIL))
}

/// Skia on a graphics card, and what it hands its work to.
pub(super) fn skia(
    adapter: IDXGIAdapter1,
    device: &ID3D12Device,
) -> Result<(DirectContext, ID3D12CommandQueue)> {
    let kind = D3D12_COMMAND_QUEUE_DESC {
        Type: D3D12_COMMAND_LIST_TYPE_DIRECT,
        ..Default::default()
    };
    // SAFETY: `kind` is there for as long as this takes.
    let queue: ID3D12CommandQueue = unsafe { device.CreateCommandQueue(&raw const kind) }?;
    let backend = d3d::BackendContext {
        adapter,
        device: device.clone(),
        queue: queue.clone(),
        memory_allocator: None,
        protected_context: Protected::No,
    };
    // SAFETY: all of it belongs together, and Skia counts itself among those
    // who have it.
    let skia = unsafe { gpu::direct_contexts::make_d3d(&backend, None) };
    Ok((skia.ok_or_else(|| wrong("Skia can't use it"))?, queue))
}

fn wrong(why: &str) -> Error {
    Error::new(E_FAIL, why)
}

/// How large frames are for a window of this size.
pub(super) fn roomy((width, height): (i32, i32)) -> (i32, i32) {
    let own = |side: i32| (side.max(0) + ROOM + STEP - 1) / STEP * STEP;
    (own(width), own(height))
}

impl Card {
    /// Gets a graphics card ready to draw what is under a window.
    pub(super) fn new(window: isize, cards: Cards) -> Result<Self> {
        let window = HWND(std::ptr::with_exposed_provenance_mut(
            window.cast_unsigned(),
        ));
        // SAFETY: nothing is handed over but a number.
        let factory: IDXGIFactory6 = unsafe { CreateDXGIFactory2(DXGI_CREATE_FACTORY_FLAGS(0)) }?;
        let (adapter, device) = adapter(&factory, cards)?;
        let (skia, queue) = skia(adapter, &device)?;
        let size = roomy((0, 0));
        let kind = DXGI_SWAP_CHAIN_DESC1 {
            Width: size.0.cast_unsigned(),
            Height: size.1.cast_unsigned(),
            Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
            BufferCount: FRAMES,
            Scaling: DXGI_SCALING_NONE,
            SwapEffect: DXGI_SWAP_EFFECT_FLIP_DISCARD,
            AlphaMode: DXGI_ALPHA_MODE_IGNORE,
            Flags: DXGI_SWAP_CHAIN_FLAG_FRAME_LATENCY_WAITABLE_OBJECT
                .0
                .cast_unsigned(),
            ..Default::default()
        };
        // SAFETY: `kind` is there for as long as this takes. When the window is
        // gone, Windows says so.
        let chain =
            unsafe { factory.CreateSwapChainForHwnd(&queue, window, &raw const kind, None, None) }?;
        let chain: IDXGISwapChain3 = chain.cast()?;
        // The window is GPUI's, so full screen is as well.
        // SAFETY: as above.
        unsafe {
            factory
                .MakeWindowAssociation(window, DXGI_MWA_NO_ALT_ENTER | DXGI_MWA_NO_WINDOW_CHANGES)
        }?;
        // SAFETY: the chain was made for this. The handle is ours to close.
        let ready = unsafe {
            chain.SetMaximumFrameLatency(1)?;
            OwnedHandle::from_raw_handle(chain.GetFrameLatencyWaitableObject().0)
        };
        Ok(Self {
            skia,
            board: None,
            size,
            ready,
            chain,
            device,
        })
    }

    /// Waits until the screen can take another frame. Without this, a window
    /// that changes its size gets stuck.
    pub(super) fn wait(&self) {
        // SAFETY: the handle is open for as long as `self` is there. When the
        // screen is asleep, the frame goes nowhere, which does no harm.
        unsafe { WaitForSingleObject(HANDLE(self.ready.as_raw_handle()), SCREEN) };
    }

    /// Draws a frame and shows it.
    pub(super) fn draw(
        &mut self,
        painter: &mut impl Painter,
        viewport: Viewport,
        spot: Spot,
    ) -> Result<Drawn> {
        let started = Instant::now();
        let size = roomy(spot.window);
        if self.size != size {
            self.resize(size)?;
        }
        let mut board = self.board(viewport)?;
        let next = painter.paint(board.canvas(), Some(&mut self.skia), viewport);

        // SAFETY: the chain has that many frames, and gives the one that is due.
        let buffer: ID3D12Resource =
            unsafe { self.chain.GetBuffer(self.chain.GetCurrentBackBufferIndex()) }?;
        let info = d3d::TextureResourceInfo {
            format: DXGI_FORMAT_B8G8R8A8_UNORM,
            level_count: 1,
            sample_quality_pattern: 0,
            ..d3d::TextureResourceInfo::from_resource(buffer)
        };
        let target = gpu::backend_render_targets::make_d3d(self.size, &info);
        let mut frame = gpu::surfaces::wrap_backend_render_target(
            &mut self.skia,
            &target,
            SurfaceOrigin::TopLeft,
            ColorType::BGRA8888,
            ColorSpace::new_srgb(),
            None,
        )
        .ok_or_else(|| self.why("Skia can't draw a frame"))?;
        let ground = spot.ground.map_or(skia_safe::Color::BLACK, |own| {
            skia_safe::Color::from_rgb(own.r, own.g, own.b)
        });
        let canvas = frame.canvas();
        canvas.clear(ground);
        let mut paint = Paint::default();
        // A page without a colour is clear, and shows the ground.
        paint.set_blend_mode(BlendMode::SrcOver);
        #[expect(clippy::cast_precision_loss, reason = "no screen has that many pixels")]
        let at = (spot.at.0 as f32, spot.at.1 as f32);
        board.draw(canvas, at, SamplingOptions::default(), Some(&paint));
        let flushed = self.skia.flush_surface_with_access(
            &mut frame,
            BackendSurfaceAccess::Present,
            &FlushInfo::default(),
        );
        let is_handed_in = flushed.is_ok() && self.skia.submit(None);
        // Nobody may have the frame when its size changes.
        drop((frame, target, info));
        if !is_handed_in {
            return Err(self.why("it took no work"));
        }
        let took = started.elapsed();
        // SAFETY: the frame is drawn, and ready to be shown.
        let shown = unsafe { self.chain.Present(1, DXGI_PRESENT(0)) };
        shown.ok()?;
        Ok(Drawn {
            next,
            took,
            is_seen: shown != DXGI_STATUS_OCCLUDED,
        })
    }

    /// Somewhere to draw the canvas by itself.
    fn board(&mut self, viewport: Viewport) -> Result<Surface> {
        let size = (viewport.width.cast_signed(), viewport.height.cast_signed());
        if let Some(own) = &self.board
            && (own.width(), own.height()) == size
        {
            return Ok(own.clone());
        }
        self.board = None;
        let color = ColorSpace::new_srgb();
        let info = ImageInfo::new(size, ColorType::BGRA8888, AlphaType::Premul, color);
        let own = gpu::surfaces::render_target(
            &mut self.skia,
            Budgeted::Yes,
            &info,
            None,
            SurfaceOrigin::TopLeft,
            None,
            None,
            None,
        );
        let own = own.ok_or_else(|| self.why("it has no memory left"))?;
        self.board = Some(own.clone());
        Ok(own)
    }

    fn resize(&mut self, size: (i32, i32)) -> Result<()> {
        // The card may still draw the last frame.
        if self.skia.flush_submit_and_sync_cpu().is_err() {
            return Err(self.why("it doesn't finish its work"));
        }
        // SAFETY: nobody has any of the frames now.
        unsafe {
            self.chain.ResizeBuffers(
                FRAMES,
                size.0.cast_unsigned(),
                size.1.cast_unsigned(),
                DXGI_FORMAT_B8G8R8A8_UNORM,
                DXGI_SWAP_CHAIN_FLAG_FRAME_LATENCY_WAITABLE_OBJECT,
            )
        }?;
        self.size = size;
        Ok(())
    }

    /// What Windows says is wrong with the card, or else this.
    fn why(&self, own: &str) -> Error {
        // SAFETY: this only asks.
        let gone = unsafe { self.device.GetDeviceRemovedReason() };
        gone.err().unwrap_or_else(|| wrong(own))
    }
}

impl Drop for Card {
    fn drop(&mut self) {
        // SAFETY: this only asks.
        if unsafe { self.device.GetDeviceRemovedReason() }.is_err() {
            // It will never finish anything.
            self.skia.abandon();
        } else {
            // The frames may only go when nobody draws them any more, and a
            // window can't have others before that. If it fails, there is
            // nothing left to wait for.
            self.board = None;
            self.skia.flush_submit_and_sync_cpu().ok();
        }
    }
}

#[cfg(test)]
#[path = "card_tests.rs"]
mod tests;
