//
//  Zoba
//  windows.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What tests need from Windows.

use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};

use gpui_kit::{
    DevicePixels, Platform as _, PlatformAtlas, PlatformHeadlessRenderer, PlatformTextSystem,
    Result, Scene, Size, WindowBackgroundAppearance, get_gamma_correction_ratios,
};
use gpui_platform_windows::WindowsPlatform;
use gpui_renderer_d3d11::{D3D11Renderer, D3D11Session, FontRenderingParams};
use image::RgbaImage;
use windows::{
    Win32::{
        Foundation::HWND,
        UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow, WINDOW_EX_STYLE, WS_POPUP},
    },
    core::w,
};

/// What sets the words of windows that nobody sees. There is one for all of
/// them, because it only comes with a hidden window of its own.
pub(crate) fn text_system() -> Arc<dyn PlatformTextSystem> {
    static OWN: OnceLock<Arc<dyn PlatformTextSystem>> = OnceLock::new();
    let own = OWN.get_or_init(|| WindowsPlatform::new(false).unwrap().text_system());
    Arc::clone(own)
}

/// A window of Windows itself that nobody sees.
pub(crate) struct Hidden(pub HWND);

impl Hidden {
    pub fn new() -> Self {
        // SAFETY: the texts are there for good, and nothing else is handed over.
        let own = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                w!("STATIC"),
                w!("Zoba"),
                WS_POPUP,
                0,
                0,
                640,
                480,
                None,
                None,
                None,
                None,
            )
        };
        Self(own.unwrap())
    }
}

impl Drop for Hidden {
    fn drop(&mut self) {
        // SAFETY: it was made on this thread, and goes once.
        unsafe { DestroyWindow(self.0) }.unwrap();
    }
}

/// Lets only one test at a time have the processor play a graphics card for
/// Direct3D 12, which has crashed when several did.
pub(crate) fn one_by_one() -> MutexGuard<'static, ()> {
    static TURN: Mutex<()> = Mutex::new(());
    TURN.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Draws a window the way GPUI does, and gives a picture of it.
struct Shown {
    renderer: D3D11Renderer,
    _window: Hidden,
}

impl PlatformHeadlessRenderer for Shown {
    fn render_scene_to_image(
        &mut self,
        scene: &Scene,
        size: Size<DevicePixels>,
    ) -> Result<RgbaImage> {
        self.renderer.resize(size);
        self.renderer
            .render_to_image(scene, WindowBackgroundAppearance::Opaque)
    }

    fn render_scene(&mut self, scene: &Scene, size: Size<DevicePixels>) -> Result<()> {
        self.render_scene_to_image(scene, size).map(drop)
    }

    fn sprite_atlas(&self) -> Arc<dyn PlatformAtlas> {
        self.renderer.sprite_atlas()
    }
}

/// What draws windows that nobody sees. GPUI has nothing for that here.
pub(crate) fn renderer() -> Result<Option<Box<dyn PlatformHeadlessRenderer>>> {
    let window = Hidden::new();
    let own = gpui_windows::Win32::Foundation::HWND(window.0.0);
    // What Windows uses until somebody says otherwise.
    let fonts = FontRenderingParams {
        gamma_ratios: get_gamma_correction_ratios(1.8),
        grayscale_enhanced_contrast: 1.0,
        subpixel_enhanced_contrast: 0.5,
        is_bgr: false,
    };
    Ok(Some(Box::new(Shown {
        renderer: D3D11Session::new(true)?.create_renderer(own, fonts)?,
        _window: window,
    })))
}
