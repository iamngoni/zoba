//
//  Zoba
//  windows.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What tests need from Windows. It has no words yet.

use std::sync::Arc;

use gpui_kit::PlatformTextSystem;

/// What sets the words of windows that nobody sees.
pub(crate) fn text_system() -> Arc<dyn PlatformTextSystem> {
    Arc::new(gpui_kit::NoopTextSystem::new())
}
