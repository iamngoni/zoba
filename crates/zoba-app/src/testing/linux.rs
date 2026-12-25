//
//  Zoba
//  linux.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What tests need from Linux.

use std::sync::Arc;

use gpui_kit::PlatformTextSystem;

/// What draws windows that nobody sees.
pub(crate) use gpui_kit::platform::current_headless_renderer as renderer;

/// What sets the words of windows that nobody sees.
pub(crate) fn text_system() -> Arc<dyn PlatformTextSystem> {
    Arc::new(gpui_renderer_wgpu::CosmicTextSystem::new("Inter"))
}
