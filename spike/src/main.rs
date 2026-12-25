use gpui_kit::*;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use skia_safe::{Color, ColorSpace, ColorType, Paint, Point as P, gpu::{self, SurfaceOrigin, d3d}, surfaces::BackendSurfaceAccess};
use std::{thread, time::{Duration, Instant}};
use windows::{Win32::{Foundation::{HWND, RECT}, Graphics::{Direct3D::D3D_FEATURE_LEVEL_11_0, Direct3D12::*, Dxgi::{*, Common::*}}}, core::Interface};

struct V;
static AT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
fn at(n: u32) { AT.store(n, std::sync::atomic::Ordering::SeqCst); }
static SIZE: std::sync::Mutex<(i32, i32)> = std::sync::Mutex::new((800, 500));
impl Render for V {
    fn render(&mut self, window: &mut gpui_kit::Window, _: &mut Context<Self>) -> impl IntoElement {
        let (s, k) = (window.viewport_size(), window.scale_factor());
        let new = ((f32::from(s.width) * k) as i32, (f32::from(s.height) * k) as i32);
        *SIZE.lock().unwrap() = new; println!("gpui draws {new:?} at {k}");
        div().size_full().flex().relative()
            .child(div().w(px(200.)).h_full().bg(rgb(0x22aa55)).child("panel, opaque"))
            .child(div().flex_1().h_full())
            .child(div().absolute().left(px(300.)).top(px(120.)).w(px(260.)).h(px(120.)).rounded(px(12.)).shadow_lg().bg(rgba(0xffffffcc)).child("popup over the canvas"))
    }
}
#[link(name = "user32")]
unsafe extern "system" { fn GetClientRect(h: *mut core::ffi::c_void, r: *mut RECT) -> i32; }

fn draw(hwnd: isize) -> windows::core::Result<()> { unsafe {
    let hwnd = HWND(hwnd as *mut _);
    let factory: IDXGIFactory6 = CreateDXGIFactory2(DXGI_CREATE_FACTORY_FLAGS(0))?;
    let mut found = None;
    for at in 0.. {
        let Ok(adapter) = factory.EnumAdapterByGpuPreference::<IDXGIAdapter1>(at, DXGI_GPU_PREFERENCE_UNSPECIFIED) else { break };
        let desc = adapter.GetDesc1()?;
        println!("adapter {at}: {} flags {:?}", String::from_utf16_lossy(&desc.Description).trim_end_matches('\0'), desc.Flags);
        let mut device: Option<ID3D12Device> = None;
        match D3D12CreateDevice(&adapter, D3D_FEATURE_LEVEL_11_0, &mut device) { Ok(()) => { found = device.map(|d| (adapter, d)); break; } Err(e) => println!("  no d3d12: {e}") }
    }
    let (adapter, device) = found.expect("a device");
    let queue: ID3D12CommandQueue = device.CreateCommandQueue(&D3D12_COMMAND_QUEUE_DESC { Type: D3D12_COMMAND_LIST_TYPE_DIRECT, ..Default::default() })?;
    let flags = DXGI_SWAP_CHAIN_FLAG_FRAME_LATENCY_WAITABLE_OBJECT;
    let desc = DXGI_SWAP_CHAIN_DESC1 { Width: 8, Height: 8, Format: DXGI_FORMAT_B8G8R8A8_UNORM, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT, BufferCount: 3, Scaling: DXGI_SCALING_NONE, SwapEffect: DXGI_SWAP_EFFECT_FLIP_DISCARD, AlphaMode: DXGI_ALPHA_MODE_IGNORE, Flags: flags.0 as u32, ..Default::default() };
    let chain: IDXGISwapChain3 = factory.CreateSwapChainForHwnd(&queue, hwnd, &desc, None, None)?.cast()?;
    println!("swap chain on GPUI's window: ok");
    println!("background: {:?}", chain.SetBackgroundColor(&DXGI_RGBA { r: 1.0, g: 0.0, b: 1.0, a: 1.0 }));
    factory.MakeWindowAssociation(hwnd, DXGI_MWA_NO_ALT_ENTER | DXGI_MWA_NO_WINDOW_CHANGES)?;
    let context = d3d::BackendContext { adapter, device: device.clone(), queue: queue.clone(), memory_allocator: None, protected_context: gpu::Protected::No };
    let mut skia = gpu::direct_contexts::make_d3d(&context, None).expect("skia on d3d12");
    let mode = std::env::var("MODE").unwrap_or_default();
    let wait = if mode == "wait" || mode == "nowait" { chain.SetMaximumFrameLatency(1)?; Some(chain.GetFrameLatencyWaitableObject()) } else { None };
    thread::spawn(|| { let start = Instant::now(); loop { thread::sleep(Duration::from_millis(500)); println!("  {:?}: at step {} of frame {}", start.elapsed(), AT.load(std::sync::atomic::Ordering::SeqCst), N.load(std::sync::atomic::Ordering::SeqCst)); } });
    let mut size = (0, 0);
    let began = Instant::now(); let mut n = 0u32;
    while began.elapsed() < Duration::from_secs(90) {
        at(1); N.store(n, std::sync::atomic::Ordering::SeqCst);
        if let Some(wait) = wait { let w = windows::Win32::System::Threading::WaitForSingleObject(wait, 200); if w.0 != 0 { println!("waited in vain {w:?}"); } }
        at(2);
        let mut r = RECT::default(); GetClientRect(hwnd.0, &mut r);
        let told = *SIZE.lock().unwrap();
        if n % 30 == 0 && told != (r.right, r.bottom) { println!("windows says {r:?}, gpui {told:?}"); }
        // Room to grow, so that nothing shows through while it is resized.
        let now = ((told.0 + 128 + 255) / 256 * 256, (told.1 + 128 + 255) / 256 * 256);
        if now != size {
            skia.flush_submit_and_sync_cpu().ok(); 
            println!("resize {now:?}: {:?}", chain.ResizeBuffers(3, now.0 as u32, now.1 as u32, DXGI_FORMAT_B8G8R8A8_UNORM, flags));
            size = now;
        }
        at(3);
        let buffer: ID3D12Resource = chain.GetBuffer(chain.GetCurrentBackBufferIndex())?;
        let info = d3d::TextureResourceInfo { format: DXGI_FORMAT_B8G8R8A8_UNORM, level_count: 1, sample_quality_pattern: 0, ..d3d::TextureResourceInfo::from_resource(buffer) };
        let target = gpu::backend_render_targets::make_d3d(size, &info);
        let start = Instant::now();
        let mut surface = gpu::surfaces::wrap_backend_render_target(&mut skia, &target, SurfaceOrigin::TopLeft, ColorType::BGRA8888, ColorSpace::new_srgb(), None).expect("wrapped");
        let c = surface.canvas();
        c.clear(Color::from_rgb(30, 60, 200));
        let mut edge = Paint::default(); edge.set_color(Color::WHITE).set_style(skia_safe::PaintStyle::Stroke).set_stroke_width(6.);
        c.draw_rect(skia_safe::Rect::from_wh(told.0 as f32, told.1 as f32), &edge);
        let mut p = Paint::default(); p.set_anti_alias(true).set_color(Color::from_rgb(250, 190, 20));
        let t = began.elapsed().as_secs_f32();
        c.draw_circle(P::new(480. + 100. * t.sin(), 200.), 90., &p);
        p.set_color(Color::from_rgb(255, 80, 120)).set_blend_mode(skia_safe::BlendMode::Difference);
        c.draw_circle(P::new(560., 230.), 70., &p);
        let blur = skia_safe::image_filters::blur((12., 12.), None, None, None).unwrap();
        c.save_layer(&skia_safe::canvas::SaveLayerRec::default().backdrop(&blur).bounds(&skia_safe::Rect::from_xywh(400., 280., 200., 80.)));
        c.restore();
        at(4);
        skia.flush_surface_with_access(&mut surface, BackendSurfaceAccess::Present, &gpu::FlushInfo::default()).ok();
        at(5);
        skia.submit(None);
        at(6);
        drop(surface); drop(target);
        at(7);
        let hr = if mode == "nowait" { chain.Present(1, DXGI_PRESENT_DO_NOT_WAIT) } else { chain.Present(1, DXGI_PRESENT(0)) };
        at(8);
        n += 1;
        if n % 200 == 1 || (hr.0 != 0 && n % 20 == 0) { println!("frame {n} {hr:?} {:?} removed {:?}", start.elapsed(), device.GetDeviceRemovedReason()); }
    }
    Ok(())
} }

fn main() {
    gpui_kit::application().with_assets(gpui_kit::assets::Assets).run(|cx| {
        gpui_kit::init(cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::new(point(px(60.), px(40.)), size(px(800.), px(500.))))),
            window_background: WindowBackgroundAppearance::Transparent,
            titlebar: Some(TitlebarOptions { title: Some("spike".into()), appears_transparent: true, traffic_light_position: None }),
            ..WindowOptions::default()
        };
        cx.open_window(options, |window, cx| {
            let RawWindowHandle::Win32(own) = HasWindowHandle::window_handle(window).unwrap().as_raw() else { panic!() };
            let own = own.hwnd.get();
            thread::spawn(move || { if let Err(e) = draw(own) { println!("FAILED: {e}"); } });
            let view = cx.new(|_| V);
            cx.new(|cx| gpui_kit::component::Root::new(view, window, cx).bg(gpui_kit::transparent_black()))
        }).detach();
    });
}
